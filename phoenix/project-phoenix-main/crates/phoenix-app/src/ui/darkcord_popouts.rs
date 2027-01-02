use std::sync::{Mutex, OnceLock};

use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder,
};

use crate::app::PhoenixApp;
use crate::theme::z;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Popout {
    Backpack,
    Music,
    VoiceSessions,
    AutoDm,
    FriendDm,
    Extras,
    AccountPanel,
    CustomProfile,
    PrivateSearch,
    Toolbox,
    VcSearch,
    SoundPad,
    EventLogs,
    SharePerms,
    WordBomb,
    ExportDm,
    PasscodeLock,
    PrevNames,
    SaveThem,
    SecureBookmarks,
    BulkFriendRemove,
    InRole,
    LoginWithToken,
    CustomStream,
    SpatialAudio,
    VoiceMessages,
    VoiceDictation,
    DoubleCall,
    SendTrail,
    DetectBlock,
    MessageLogger,
    LockGroup,
    CancelFriendRequest,
    CompactMode,
    CreateTheme,
    HypeSquadChanger,
    IconViewer,
    MacOsButtons,
    LiveWallpaper,
    MemberCount,
    ResetTheServer,
    ServerCloner,
    ServerUserMessager,
    DarkcordTutorial,
    EquicordHelper,
    DoubleEmoji,
    GhostClient,
    FakePerm,
    FastDiscord,
    NsfwGateBypass,
    Optimisations,
    QxChat,
    ShowHiddenChannels,
    SmoothType,
    FakeDm,
}

struct PopoutState {
    active: Option<Popout>,
    drag_offset: (f32, f32),
}

fn state() -> &'static Mutex<PopoutState> {
    static ST: OnceLock<Mutex<PopoutState>> = OnceLock::new();
    ST.get_or_init(|| Mutex::new(PopoutState { active: None, drag_offset: (0.0, 0.0) }))
}

pub fn toggle(p: Popout) {
    if let Ok(mut st) = state().lock() {
        if st.active == Some(p) {
            st.active = None;
        } else {
            st.active = Some(p);
            st.drag_offset = (0.0, 0.0);
        }
    }
}

pub fn open(p: Popout) {
    if let Ok(mut st) = state().lock() {
        if st.active != Some(p) {
            st.active = Some(p);
            st.drag_offset = (0.0, 0.0);
        }
    }
}

pub fn close() {
    if let Ok(mut st) = state().lock() {
        st.active = None;
    }
}

pub fn is_open(p: Popout) -> bool {
    state().lock().ok().and_then(|st| st.active) == Some(p)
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
        .px(z(9.))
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

pub(super) fn shell_card(
    id: &'static str,
    title: &'static str,
    badge: Option<String>,
    width: f32,
    e_close: gpui::Entity<PhoenixApp>,
    body: impl IntoElement,
) -> AnyElement {
    div()
        .id(id)
        .w(z(width))
        .rounded(z(18.))
        .bg(gpui::rgba(0x14111ee8))
        .border_1()
        .border_color(gpui::rgba(0xc084fc44))
        .shadow_lg()
        .overflow_hidden()
        .flex()
        .flex_col()
        .child(
            div()
                .w_full()
                .px(z(12.))
                .py(z(9.))
                .border_b_1()
                .border_color(gpui::rgba(0xc084fc24))
                .flex()
                .items_center()
                .gap(z(8.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(z(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(gpui::rgb(0xf5f2ff))
                        .text_ellipsis()
                        .child(title),
                )
                .when_some(badge, |d, b| {
                    d.child(
                        div()
                            .px(z(7.))
                            .py(z(1.))
                            .rounded_full()
                            .bg(gpui::rgba(0x7c3aed66))
                            .text_size(z(10.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(gpui::rgb(0xe9d5ff))
                            .child(b),
                    )
                })
                .child(
                    pill_btn(format!("{id}-close"), "×", gpui::rgba(0xffffff1a), gpui::rgb(0xf5f2ff))
                        .on_click(move |_, _, cx| {
                            close();
                            e_close.update(cx, |_, cx| cx.notify());
                        }),
                ),
        )
        .child(div().w_full().p(z(10.)).flex().flex_col().gap(z(8.)).child(body))
        .into_any_element()
}

fn render_music(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let sc = phoenix_darkcord::soundcord_state();
    let (tab, search_mode, loop_on, shuffle_on, island_on, output_dev, favs_raw, recent_urls, recent_titles, last_query) = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        (
            c.get_str("soundcloudPlayer", "uiTab", "search"),
            c.get_str("soundcloudPlayer", "searchMode", "both"),
            c.get_bool("soundcloudPlayer", "loop", false),
            c.get_bool("soundcloudPlayer", "shuffle", false),
            c.get_bool("soundcloudPlayer", "enableDynamicIsland", false),
            c.get_str("soundcloudPlayer", "outputDevice", "Default Output"),
            c.get_string_list("soundcloudPlayer", "favorites"),
            c.get_string_list("soundcloudPlayer", "recentUrls"),
            c.get_string_list("soundcloudPlayer", "recentTitles"),
            c.get_str("soundcloudPlayer", "lastQuery", ""),
        )
    };
    let e_cl = cx.entity();
    let e_search = cx.entity();
    let e_local = cx.entity();
    let e_t_s = cx.entity();
    let e_t_f = cx.entity();
    let e_out = cx.entity();
    let e_island = cx.entity();
    let e_shuf = cx.entity();
    let e_prev = cx.entity();
    let e_play = cx.entity();
    let e_next = cx.entity();
    let e_stop = cx.entity();
    let e_loop = cx.entity();
    let e_vd = cx.entity();
    let e_vu = cx.entity();

    let cur_url_init = if !sc.url.is_empty() { sc.url.clone() } else { last_query.clone() };
    let vol = sc.volume;
    let out_init = output_dev.clone();

    // Source mode pills: SoundCloud | YouTube | Both | Island
    let mut mode_row = div().flex().flex_row().items_center().justify_between().gap(z(4.));
    let mut left_modes = div().flex().flex_row().gap(z(4.));
    for (mid, mlabel) in [("soundcloud", "SoundCloud"), ("youtube", "YouTube"), ("both", "Both")] {
        let active = search_mode == mid;
        let e_m = cx.entity();
        left_modes = left_modes.child(
            pill_btn(
                format!("dcp-sc-mode-{mid}"),
                mlabel,
                if active { gpui::rgb(0x7c3aed) } else { gpui::rgba(0xffffff12) },
                gpui::rgb(0xffffff),
            )
            .on_click(move |_, _, cx| {
                let mut h = phoenix_darkcord::host().write();
                h.config_mut().set_value("soundcloudPlayer", "searchMode", serde_json::json!(mid));
                let _ = h.save_config();
                drop(h);
                e_m.update(cx, |_, cx| cx.notify());
            }),
        );
    }
    mode_row = mode_row
        .child(left_modes)
        .child(
            pill_btn(
                "dcp-sc-island",
                if island_on { "Island: ON" } else { "Island: OFF" },
                if island_on { gpui::rgb(0x23a55a) } else { gpui::rgba(0xffffff12) },
                gpui::rgb(0xffffff),
            )
            .on_click(move |_, _, cx| {
                let mut h = phoenix_darkcord::host().write();
                let next = !h.config().get_bool("soundcloudPlayer", "enableDynamicIsland", false);
                h.config_mut().set_value("soundcloudPlayer", "enableDynamicIsland", serde_json::json!(next));
                let _ = h.save_config();
                drop(h);
                e_island.update(cx, |a, cx| {
                    a.parity_toast(format!("Music Dynamic Island: {}", if next { "ON" } else { "OFF" }), cx);
                    cx.notify();
                });
            }),
        );

    // Track list (Queue/Recent vs Favorites)
    let mut list = div()
        .id("dcp-sc-list")
        .flex()
        .flex_col()
        .gap(z(5.))
        .max_h(z(190.))
        .overflow_y_scroll();
    if tab == "favs" {
        if favs_raw.is_empty() {
            list = list.child(
                div().p(z(12.)).text_size(z(10.5)).text_color(gpui::rgb(0x9e97b0)).child("No favorites saved"),
            );
        } else {
            for (fi, fu) in favs_raw.iter().enumerate() {
                let fu_play = fu.clone();
                let fu_del = fu.clone();
                let is_cur = !sc.url.is_empty() && &sc.url == fu;
                let e_fp = cx.entity();
                let e_fd = cx.entity();
                let display_title = std::path::Path::new(fu)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .filter(|s| !fu.starts_with("http"))
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| fu.clone());
                list = list.child(
                    div()
                        .px(z(8.))
                        .py(z(6.))
                        .rounded(z(7.))
                        .bg(if is_cur { gpui::rgba(0x7c3aed2e) } else { gpui::rgba(0xffffff0e) })
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(z(6.))
                        .child(
                            div()
                                .flex_1()
                                .text_size(z(10.5))
                                .text_color(gpui::rgb(0xf5f2ff))
                                .text_ellipsis()
                                .child(display_title),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(z(4.))
                                .child(
                                    pill_btn(format!("dcp-sc-fp-{fi}"), "Play", gpui::rgb(0x7c3aed), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                                        let title = std::path::Path::new(&fu_play)
                                            .file_name()
                                            .and_then(|s| s.to_str())
                                            .filter(|s| !fu_play.starts_with("http"))
                                            .map(|s| s.to_string())
                                            .unwrap_or_else(|| fu_play.clone());
                                        phoenix_darkcord::soundcord_set_track(title, "Favorite".to_string(), fu_play.clone());
                                        phoenix_darkcord::play_music_url(&fu_play, "soundcloudPlayer");
                                        e_fp.update(cx, |a, cx| {
                                            a.parity_toast("Playing favorite track.", cx);
                                            cx.notify();
                                        });
                                    }),
                                )
                                .child(
                                    pill_btn(format!("dcp-sc-fd-{fi}"), "×", gpui::rgba(0xef44442c), gpui::rgb(0xfca5a5)).on_click(move |_, _, cx| {
                                        let mut h = phoenix_darkcord::host().write();
                                        let mut v = h.config().get_string_list("soundcloudPlayer", "favorites");
                                        v.retain(|x| x != &fu_del);
                                        h.config_mut().set_value("soundcloudPlayer", "favorites", serde_json::json!(v));
                                        let _ = h.save_config();
                                        drop(h);
                                        e_fd.update(cx, |_, cx| cx.notify());
                                    }),
                                ),
                        ),
                );
            }
        }
    } else if recent_urls.is_empty() && sc.title.is_empty() && sc.url.is_empty() {
        list = list.child(
            div().p(z(12.)).text_size(z(10.5)).text_color(gpui::rgb(0x9e97b0)).child("Search a link or click Local File to load tracks."),
        );
    } else {
        // Show current track first if not in recent_urls, then saved queue/recent tracks
        let mut rows: Vec<(String, String)> = Vec::new();
        if !sc.url.is_empty() && !recent_urls.iter().any(|x| x == &sc.url) {
            rows.push((sc.url.clone(), if sc.title.is_empty() { sc.url.clone() } else { sc.title.clone() }));
        }
        for (i, u) in recent_urls.iter().enumerate() {
            let t = recent_titles.get(i).cloned().filter(|x| !x.is_empty()).unwrap_or_else(|| u.clone());
            rows.push((u.clone(), t));
        }
        for (ri, (ru, rt)) in rows.into_iter().enumerate() {
            let is_cur = !sc.url.is_empty() && sc.url == ru;
            let is_fav = favs_raw.iter().any(|x| x == &ru);
            let ru_play = ru.clone();
            let rt_play = rt.clone();
            let ru_fav = ru.clone();
            let ru_del = ru.clone();
            let e_rp = cx.entity();
            let e_rf = cx.entity();
            let e_rd = cx.entity();
            list = list.child(
                div()
                    .p(z(7.))
                    .rounded(z(8.))
                    .bg(if is_cur { gpui::rgba(0x7c3aed2e) } else { gpui::rgba(0xffffff0d) })
                    .border_1()
                    .border_color(if is_cur { gpui::rgba(0x7c3aed66) } else { gpui::rgba(0xffffff12) })
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(z(6.))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(div().text_size(z(10.5)).font_weight(if is_cur { FontWeight::SEMIBOLD } else { FontWeight::NORMAL }).text_color(gpui::rgb(0xf5f2ff)).text_ellipsis().child(rt))
                            .child(div().text_size(z(9.)).text_color(gpui::rgb(0x9e97b0)).text_ellipsis().child(if ru.starts_with("http") { search_mode.to_uppercase() } else { "LOCAL AUDIO".to_string() })),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(z(4.))
                            .child(pill_btn(format!("dcp-sc-rp-{ri}"), "Play", gpui::rgb(0x7c3aed), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                                let artist = if ru_play.starts_with("http") { "SoundCloud / YouTube" } else { "Local Audio" };
                                phoenix_darkcord::soundcord_set_track(rt_play.clone(), artist.to_string(), ru_play.clone());
                                phoenix_darkcord::play_music_url(&ru_play, "soundcloudPlayer");
                                e_rp.update(cx, |_, cx| cx.notify());
                            }))
                            .child(pill_btn(format!("dcp-sc-rf-{ri}"), if is_fav { "★" } else { "☆" }, if is_fav { gpui::rgba(0xf59e0b44) } else { gpui::rgba(0xffffff16) }, gpui::rgb(0xfde68a)).on_click(move |_, _, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let mut v = h.config().get_string_list("soundcloudPlayer", "favorites");
                                if v.iter().any(|x| x == &ru_fav) {
                                    v.retain(|x| x != &ru_fav);
                                } else {
                                    v.push(ru_fav.clone());
                                }
                                h.config_mut().set_value("soundcloudPlayer", "favorites", serde_json::json!(v));
                                let _ = h.save_config();
                                drop(h);
                                e_rf.update(cx, |_, cx| cx.notify());
                            }))
                            .child(pill_btn(format!("dcp-sc-rd-{ri}"), "×", gpui::rgba(0xef444424), gpui::rgb(0xfca5a5)).on_click(move |_, _, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let mut us = h.config().get_string_list("soundcloudPlayer", "recentUrls");
                                let mut ts = h.config().get_string_list("soundcloudPlayer", "recentTitles");
                                if let Some(pos) = us.iter().position(|x| x == &ru_del) {
                                    us.remove(pos);
                                    if pos < ts.len() { ts.remove(pos); }
                                    h.config_mut().set_value("soundcloudPlayer", "recentUrls", serde_json::json!(us));
                                    h.config_mut().set_value("soundcloudPlayer", "recentTitles", serde_json::json!(ts));
                                    let _ = h.save_config();
                                }
                                drop(h);
                                e_rd.update(cx, |_, cx| cx.notify());
                            })),
                    ),
            );
        }
    }

    let prev_list = if tab == "favs" || recent_urls.is_empty() { favs_raw.clone() } else { recent_urls.clone() };
    let next_list = prev_list.clone();
    let cur_for_prev = sc.url.clone();
    let cur_for_next = sc.url.clone();

    let body = div()
        .flex()
        .flex_col()
        .gap(z(8.))
        // Output device row
        .child(
            div().flex().items_center().justify_between().gap(z(6.))
                .child(div().text_size(z(9.5)).text_color(gpui::rgb(0x9e97b0)).child(format!("Output: {output_dev}")))
                .child(pill_btn("dcp-sc-out", "Device", gpui::rgba(0xffffff14), gpui::rgb(0xd8d4e6)).on_click(move |_, _, cx| {
                    let init = out_init.clone();
                    e_out.update(cx, |a, cx| {
                        open_form(
                            a,
                            "SoundCord Output Device",
                            vec![crate::ui::modals::Field::new("Output Device".into(), "Default Output".into(), init)],
                            "Save",
                            move |a, vals, cx| {
                                let d = vals.first().map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).unwrap_or_else(|| "Default Output".into());
                                let mut h = phoenix_darkcord::host().write();
                                h.config_mut().set_value("soundcloudPlayer", "outputDevice", serde_json::json!(d));
                                let _ = h.save_config();
                                drop(h);
                                a.parity_toast("Saved output device.", cx);
                                cx.notify();
                            },
                            cx,
                        );
                    });
                })),
        )
        // Search bar + Local File Explorer button
        .child(
            div().flex().flex_row().items_center().gap(z(6.))
                .child(
                    div()
                        .id("dcp-sc-search-box")
                        .flex_1()
                        .px(z(8.))
                        .py(z(5.))
                        .rounded(z(6.))
                        .bg(gpui::rgba(0xffffff0f))
                        .border_1()
                        .border_color(gpui::rgba(0xffffff18))
                        .text_size(z(10.5))
                        .text_color(if last_query.is_empty() { gpui::rgb(0x8e88a3) } else { gpui::rgb(0xf5f2ff) })
                        .cursor_pointer()
                        .on_click(move |_, _, cx| {
                            let init = cur_url_init.clone();
                            e_search.update(cx, |a, cx| {
                                open_form(
                                    a,
                                    "Darko's Music Tool",
                                    vec![crate::ui::modals::Field::new("URL or Query".into(), "Search or paste SoundCloud / YouTube link...".into(), init)],
                                    "Load & Play",
                                    move |a, vals, cx| {
                                        let u = vals.first().map(|x| x.trim().to_string()).unwrap_or_default();
                                        if !u.is_empty() {
                                            let mut h = phoenix_darkcord::host().write();
                                            let mut us = h.config().get_string_list("soundcloudPlayer", "recentUrls");
                                            let mut ts = h.config().get_string_list("soundcloudPlayer", "recentTitles");
                                            if !us.iter().any(|x| x == &u) {
                                                us.insert(0, u.clone());
                                                ts.insert(0, u.clone());
                                                us.truncate(20);
                                                ts.truncate(20);
                                                h.config_mut().set_value("soundcloudPlayer", "recentUrls", serde_json::json!(us));
                                                h.config_mut().set_value("soundcloudPlayer", "recentTitles", serde_json::json!(ts));
                                            }
                                            h.config_mut().set_value("soundcloudPlayer", "lastQuery", serde_json::json!(u));
                                            let _ = h.save_config();
                                            drop(h);
                                            phoenix_darkcord::soundcord_set_track(u.clone(), "SoundCloud / YouTube".to_string(), u.clone());
                                            phoenix_darkcord::play_music_url(&u, "soundcloudPlayer");
                                            a.parity_toast("Loaded track into Darko's Music Tool.", cx);
                                        }
                                        cx.notify();
                                    },
                                    cx,
                                );
                            });
                        })
                        .child(if last_query.is_empty() { "Search or paste SoundCloud / YouTube link...".to_string() } else { last_query }),
                )
                .child(
                    pill_btn("dcp-sc-local", "Local File", gpui::rgb(0x4c1d95), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                        let rx = cx.prompt_for_paths(gpui::PathPromptOptions {
                            files: true,
                            directories: false,
                            multiple: false,
                            prompt: Some(gpui::SharedString::from("Select audio file for Darko's Music Tool")),
                        });
                        let ent = e_local.clone();
                        cx.spawn(async move |cx| {
                            if let Ok(Ok(Some(paths))) = rx.await {
                                if let Some(p) = paths.into_iter().next() {
                                    let path_str = p.to_string_lossy().to_string();
                                    let title = p.file_name().and_then(|s| s.to_str()).unwrap_or("Local Audio").to_string();
                                    let mut h = phoenix_darkcord::host().write();
                                    let mut us = h.config().get_string_list("soundcloudPlayer", "recentUrls");
                                    let mut ts = h.config().get_string_list("soundcloudPlayer", "recentTitles");
                                    if !us.iter().any(|x| x == &path_str) {
                                        us.insert(0, path_str.clone());
                                        ts.insert(0, title.clone());
                                        us.truncate(20);
                                        ts.truncate(20);
                                        h.config_mut().set_value("soundcloudPlayer", "recentUrls", serde_json::json!(us));
                                        h.config_mut().set_value("soundcloudPlayer", "recentTitles", serde_json::json!(ts));
                                    }
                                    let _ = h.save_config();
                                    drop(h);
                                    phoenix_darkcord::soundcord_set_track(title.clone(), "Local Audio".to_string(), path_str.clone());
                                    phoenix_darkcord::play_music_url(&path_str, "soundcloudPlayer");
                                    let _ = ent.update(cx, |a, cx| {
                                        a.parity_toast(format!("Playing local audio: {title}"), cx);
                                        cx.notify();
                                    });
                                }
                            }
                        }).detach();
                    }),
                ),
        )
        // Mode selector (SoundCloud | YouTube | Both | Island)
        .child(mode_row)
        // Tabs (Queue / Search | Favorites (N))
        .child(
            div().flex().flex_row().gap(z(6.))
                .child(pill_btn("dcp-sc-tab-s", format!("Queue ({})", recent_urls.len()), if tab != "favs" { gpui::rgb(0x7c3aed) } else { gpui::rgba(0xffffff14) }, gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    h.config_mut().set_value("soundcloudPlayer", "uiTab", serde_json::json!("search"));
                    let _ = h.save_config();
                    drop(h);
                    e_t_s.update(cx, |_, cx| cx.notify());
                }))
                .child(pill_btn("dcp-sc-tab-f", format!("Favorites ({})", favs_raw.len()), if tab == "favs" { gpui::rgb(0x7c3aed) } else { gpui::rgba(0xffffff14) }, gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    h.config_mut().set_value("soundcloudPlayer", "uiTab", serde_json::json!("favs"));
                    let _ = h.save_config();
                    drop(h);
                    e_t_f.update(cx, |_, cx| cx.notify());
                })),
        )
        .child(list)
        // Now Playing transport bar
        .child(
            div()
                .pt(z(6.))
                .border_t_1()
                .border_color(gpui::rgba(0xffffff14))
                .flex()
                .items_center()
                .justify_between()
                .gap(z(4.))
                .child(
                    div().flex().gap(z(4.))
                        .child(pill_btn("dcp-sc-prev", "⏮", gpui::rgba(0xffffff14), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                            if !prev_list.is_empty() {
                                let idx = prev_list.iter().position(|x| x == &cur_for_prev).unwrap_or(0);
                                let next_i = (idx + prev_list.len() - 1) % prev_list.len();
                                let u = prev_list[next_i].clone();
                                let title = std::path::Path::new(&u).file_name().and_then(|s| s.to_str()).filter(|_| !u.starts_with("http")).map(|s| s.to_string()).unwrap_or_else(|| u.clone());
                                phoenix_darkcord::soundcord_set_track(title, "Queue".into(), u.clone());
                                phoenix_darkcord::play_music_url(&u, "soundcloudPlayer");
                            }
                            e_prev.update(cx, |_, cx| cx.notify());
                        }))
                        .child(pill_btn("dcp-sc-play", if sc.playing { "Pause" } else { "Play" }, gpui::rgb(0x7c3aed), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                            phoenix_darkcord::soundcord_toggle_play();
                            e_play.update(cx, |_, cx| cx.notify());
                        }))
                        .child(pill_btn("dcp-sc-next", "⏭", gpui::rgba(0xffffff14), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                            if !next_list.is_empty() {
                                let idx = next_list.iter().position(|x| x == &cur_for_next).unwrap_or(0);
                                let next_i = if shuffle_on && next_list.len() > 1 {
                                    (idx + 1 + (next_list.len() / 2)) % next_list.len()
                                } else {
                                    (idx + 1) % next_list.len()
                                };
                                let u = next_list[next_i].clone();
                                let title = std::path::Path::new(&u).file_name().and_then(|s| s.to_str()).filter(|_| !u.starts_with("http")).map(|s| s.to_string()).unwrap_or_else(|| u.clone());
                                phoenix_darkcord::soundcord_set_track(title, "Queue".into(), u.clone());
                                phoenix_darkcord::play_music_url(&u, "soundcloudPlayer");
                            }
                            e_next.update(cx, |_, cx| cx.notify());
                        }))
                        .child(pill_btn("dcp-sc-stop", "Stop", gpui::rgba(0xef44442c), gpui::rgb(0xfca5a5)).on_click(move |_, _, cx| {
                            phoenix_darkcord::soundcord_clear();
                            e_stop.update(cx, |_, cx| cx.notify());
                        }))
                        .child(pill_btn("dcp-sc-shuf", "Shuf", if shuffle_on { gpui::rgb(0x7c3aed) } else { gpui::rgba(0xffffff14) }, gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            h.config_mut().set_value("soundcloudPlayer", "shuffle", serde_json::json!(!shuffle_on));
                            let _ = h.save_config();
                            drop(h);
                            e_shuf.update(cx, |_, cx| cx.notify());
                        }))
                        .child(pill_btn("dcp-sc-loop", "Loop", if loop_on { gpui::rgb(0x23a55a) } else { gpui::rgba(0xffffff14) }, gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            h.config_mut().set_value("soundcloudPlayer", "loop", serde_json::json!(!loop_on));
                            let _ = h.save_config();
                            drop(h);
                            e_loop.update(cx, |_, cx| cx.notify());
                        })),
                )
                .child(
                    div().flex().items_center().gap(z(4.))
                        .child(pill_btn("dcp-sc-vd", "−", gpui::rgba(0xffffff14), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                            phoenix_darkcord::soundcord_set_volume(vol.saturating_sub(10));
                            e_vd.update(cx, |_, cx| cx.notify());
                        }))
                        .child(div().text_size(z(9.5)).text_color(gpui::rgb(0xd8d4e6)).child(format!("{vol}%")))
                        .child(pill_btn("dcp-sc-vu", "+", gpui::rgba(0xffffff14), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                            phoenix_darkcord::soundcord_set_volume(vol.saturating_add(10).min(100));
                            e_vu.update(cx, |_, cx| cx.notify());
                        })),
                ),
        );
    shell_card("dcp-music", "Darko's Music Tool", Some(if sc.playing { "PLAYING".to_string() } else { "IDLE".to_string() }), 460., e_cl, body)
}

fn user_chip(
    id: impl Into<gpui::ElementId>,
    app: &PhoenixApp,
    uid: u64,
    name: String,
    size: f32,
    cx: &mut Context<PhoenixApp>,
) -> gpui::Stateful<gpui::Div> {
    let user_opt = app.users.get(&crate::model::Id(uid));
    let e_prof = cx.entity();
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(z(5.))
        .min_w_0()
        .cursor_pointer()
        .hover(|s| s.opacity(0.88))
        .on_click(move |_, _, cx| {
            e_prof.update(cx, |a, cx| {
                a.open_profile_modal(crate::model::Id(uid), cx);
            });
        })
        .child(crate::ui::avatar(user_opt, size))
        .child(
            div()
                .text_size(z(10.))
                .text_color(gpui::rgb(0xe9e4f5))
                .text_ellipsis()
                .child(name),
        )
}

fn open_form(
    _app: &mut PhoenixApp,
    title: impl Into<gpui::SharedString>,
    fields: Vec<crate::ui::modals::Field>,
    submit: impl Into<gpui::SharedString>,
    on_submit: impl Fn(&mut PhoenixApp, Vec<String>, &mut Context<PhoenixApp>) + 'static,
    _cx: &mut Context<PhoenixApp>,
) {
    crate::actions::open_modal(crate::ui::modals::Modal::Form(crate::ui::modals::Form {
        title: title.into(),
        subtitle: None,
        fields,
        choices: Vec::new(),
        choice: None,
        check: None,
        submit: submit.into(),
        danger: false,
        preview: None,
        width: 420.,
        on_submit: std::rc::Rc::new(move |app, vals, _, cx| {
            on_submit(app, vals, cx);
            crate::actions::close_modal();
        }),
    }), None);
}

fn vs_fmt_dur(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{h}h {m:02}m")
    } else if m > 0 {
        format!("{m}m {s:02}s")
    } else {
        format!("{s}s")
    }
}

fn vs_fmt_clock(unix: u64) -> String {
    let day = unix % 86_400;
    let h = day / 3600;
    let m = (day % 3600) / 60;
    format!("{h:02}:{m:02}")
}

fn render_voice_sessions(app: &PhoenixApp, cx: &mut Context<PhoenixApp>) -> AnyElement {
    let active_records = phoenix_darkcord::plugins::hooks::VoiceSessionsPlugin::active_sessions();
    let history = phoenix_darkcord::plugins::hooks::VoiceSessionsPlugin::history_sessions();
    let now_unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let (active_only, selected_ch, filter_text, collapsed_raw, expanded_guilds_raw, expanded_chs_raw) = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        (
            c.get_bool("voiceSessions", "activeOnly", true),
            c.get_str("voiceSessions", "selectedChannel", ""),
            c.get_str("voiceSessions", "filterText", ""),
            c.get_str("voiceSessions", "collapsedSessions", ""),
            c.get_str("voiceSessions", "expandedGuilds", ""),
            c.get_str("voiceSessions", "expandedChannels", ""),
        )
    };
    let q_lower = filter_text.trim().to_lowercase();
    let e_cl = cx.entity();
    let e_all = cx.entity();
    let e_act = cx.entity();
    let e_search = cx.entity();
    let e_clear_q = cx.entity();
    let e_clear_hist = cx.entity();
    let e_copy = cx.entity();

    // Group guilds -> channels (live + tracked history)
    let mut guild_map: std::collections::BTreeMap<u64, (String, Vec<(u64, String, Vec<(u64, String)>, usize)>)> =
        std::collections::BTreeMap::new();
    let mut ch_meta: std::collections::BTreeMap<u64, (u64, String, String)> = std::collections::BTreeMap::new();

    for ch in app.channels.values() {
        let Some(gid) = ch.guild else { continue; };
        let gname = app
            .guilds
            .iter()
            .find(|g| g.id == gid)
            .map(|g| g.name.to_string())
            .unwrap_or_else(|| format!("Server {}", gid.0));
        let cname = ch.name.to_string();
        ch_meta.insert(ch.id.0, (gid.0, gname.clone(), cname.clone()));
        let live_users: Vec<(u64, String)> = ch
            .voice_users
            .iter()
            .map(|uid| {
                let name = app
                    .users
                    .get(uid)
                    .map(|u| u.display_name.to_string())
                    .unwrap_or_else(|| uid.0.to_string());
                (uid.0, name)
            })
            .collect();
        let sess_count = active_records.iter().filter(|r| r.channel_id == ch.id.0).count()
            + history.iter().filter(|r| r.channel_id == ch.id.0).count();
        if !live_users.is_empty() || (!active_only && sess_count > 0) {
            if q_lower.is_empty()
                || gname.to_lowercase().contains(&q_lower)
                || cname.to_lowercase().contains(&q_lower)
            {
                let entry = guild_map.entry(gid.0).or_insert_with(|| (gname.clone(), Vec::new()));
                entry.1.push((ch.id.0, cname, live_users, sess_count));
            }
        }
    }

    // Also include history-only channels not currently in app.channels when !active_only
    if !active_only {
        for rec in history.iter().chain(active_records.iter()) {
            if ch_meta.contains_key(&rec.channel_id) {
                continue;
            }
            let gid = rec.guild_id.unwrap_or(0);
            let gname = app
                .guilds
                .iter()
                .find(|g| g.id.0 == gid)
                .map(|g| g.name.to_string())
                .unwrap_or_else(|| if gid == 0 { "Direct / Other".to_string() } else { format!("Server {gid}") });
            let cname = format!("vc-{}", rec.channel_id);
            if !q_lower.is_empty()
                && !gname.to_lowercase().contains(&q_lower)
                && !cname.to_lowercase().contains(&q_lower)
            {
                continue;
            }
            ch_meta.insert(rec.channel_id, (gid, gname.clone(), cname.clone()));
            let entry = guild_map.entry(gid).or_insert_with(|| (gname, Vec::new()));
            let count = active_records.iter().filter(|r| r.channel_id == rec.channel_id).count()
                + history.iter().filter(|r| r.channel_id == rec.channel_id).count();
            entry.1.push((rec.channel_id, cname, Vec::new(), count));
        }
    }

    let mut guild_rows: Vec<(u64, String, usize, usize, Vec<(u64, String, Vec<(u64, String)>, usize)>)> =
        guild_map
            .into_iter()
            .map(|(gid, (gname, mut chs))| {
                chs.sort_by(|a, b| b.2.len().cmp(&a.2.len()).then_with(|| b.3.cmp(&a.3)));
                let live_total: usize = chs.iter().map(|c| c.2.len()).sum();
                let sess_total: usize = chs.iter().map(|c| c.3).sum();
                (gid, gname, live_total, sess_total, chs)
            })
            .collect();
    guild_rows.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| b.3.cmp(&a.3)).then_with(|| a.1.cmp(&b.1)));

    let first_ch_id = guild_rows
        .first()
        .and_then(|g| g.4.first())
        .map(|c| c.0);
    let selected_id: Option<u64> = selected_ch
        .parse::<u64>()
        .ok()
        .filter(|id| ch_meta.contains_key(id))
        .or(first_ch_id);

    // Build Left Sidebar (matches .vs-sidebar)
    let f_edit = filter_text.clone();
    let mut left = div()
        .w(z(230.))
        .flex_none()
        .flex()
        .flex_col()
        .gap(z(6.))
        .pr(z(6.))
        .border_r_1()
        .border_color(gpui::rgba(0xffffff12))
        .child(
            div()
                .flex()
                .items_center()
                .gap(z(4.))
                .child(
                    div()
                        .id("dcp-vs-search")
                        .flex_1()
                        .px(z(8.))
                        .py(z(5.))
                        .rounded(z(6.))
                        .bg(gpui::rgba(0xffffff0f))
                        .border_1()
                        .border_color(gpui::rgba(0xffffff18))
                        .text_size(z(10.5))
                        .text_color(if filter_text.is_empty() { gpui::rgb(0x8e88a3) } else { gpui::rgb(0xf5f2ff) })
                        .cursor_pointer()
                        .on_click(move |_, _, cx| {
                            let init = f_edit.clone();
                            e_search.update(cx, |a, cx| {
                                open_form(
                                    a,
                                    "Filter Servers / Channels",
                                    vec![crate::ui::modals::Field::new("Filter".into(), "Filter servers...".into(), init)],
                                    "Apply",
                                    move |a, vals, cx| {
                                        let v = vals.first().cloned().unwrap_or_default();
                                        let mut h = phoenix_darkcord::host().write();
                                        h.config_mut().set_value("voiceSessions", "filterText", serde_json::json!(v));
                                        let _ = h.save_config();
                                        drop(h);
                                        cx.notify();
                                    },
                                    cx,
                                );
                            });
                        })
                        .child(if filter_text.is_empty() { "Filter servers...".to_string() } else { filter_text.clone() }),
                )
                .when(!filter_text.is_empty(), |d| {
                    d.child(pill_btn("dcp-vs-clr-q", "×", gpui::rgba(0xffffff16), gpui::rgb(0xf5f2ff)).on_click(move |_, _, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        h.config_mut().set_value("voiceSessions", "filterText", serde_json::json!(""));
                        let _ = h.save_config();
                        drop(h);
                        e_clear_q.update(cx, |_, cx| cx.notify());
                    }))
                }),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap(z(4.))
                .child(
                    pill_btn(
                        "dcp-vs-all",
                        "All Tracked",
                        if !active_only { gpui::rgb(0x7c3aed) } else { gpui::rgba(0xffffff16) },
                        gpui::rgb(0xffffff),
                    )
                    .on_click(move |_, _, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        h.config_mut().set_value("voiceSessions", "activeOnly", serde_json::json!(false));
                        let _ = h.save_config();
                        drop(h);
                        e_all.update(cx, |_, cx| cx.notify());
                    }),
                )
                .child(
                    pill_btn(
                        "dcp-vs-active",
                        "Active Only",
                        if active_only { gpui::rgb(0x7c3aed) } else { gpui::rgba(0xffffff16) },
                        gpui::rgb(0xffffff),
                    )
                    .on_click(move |_, _, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        h.config_mut().set_value("voiceSessions", "activeOnly", serde_json::json!(true));
                        let _ = h.save_config();
                        drop(h);
                        e_act.update(cx, |_, cx| cx.notify());
                    }),
                ),
        );

    let mut tree = div().id("dcp-vs-left").flex().flex_col().gap(z(4.)).max_h(z(290.)).overflow_y_scroll();
    for (gi, (gid, gname, live_total, sess_total, chs)) in guild_rows.iter().enumerate() {
        let g_key = gid.to_string();
        let has_selected_ch = selected_id.is_some_and(|sid| chs.iter().any(|c| c.0 == sid));
        let explicit_expanded = expanded_guilds_raw.split(',').any(|x| x == g_key);
        let explicit_collapsed = expanded_guilds_raw.split(',').any(|x| x == format!("-{g_key}"));
        // Matches Electron voiceSessions: collapsed by default unless searching, expanded, or holding selected channel
        let is_expanded = !q_lower.is_empty() || (!explicit_collapsed && (explicit_expanded || has_selected_ch));
        let initials: String = gname.chars().take(2).collect::<String>().to_uppercase();
        let e_g = cx.entity();
        let exp_copy = expanded_guilds_raw.clone();
        let badge_num = if *live_total > 0 { *live_total } else { *sess_total };
        tree = tree.child(
            div()
                .id(format!("dcp-vs-g-{gi}"))
                .px(z(6.))
                .py(z(4.))
                .rounded(z(6.))
                .bg(gpui::rgba(0xffffff0a))
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_between()
                .on_click(move |_, _, cx| {
                    let mut set: std::collections::BTreeSet<String> = exp_copy
                        .split(',')
                        .filter(|x| !x.is_empty())
                        .map(|x| x.to_string())
                        .collect();
                    let neg = format!("-{g_key}");
                    if is_expanded {
                        set.remove(&g_key);
                        set.insert(neg);
                    } else {
                        set.remove(&neg);
                        set.insert(g_key.clone());
                    }
                    let next = set.into_iter().collect::<Vec<_>>().join(",");
                    let mut h = phoenix_darkcord::host().write();
                    h.config_mut().set_value("voiceSessions", "expandedGuilds", serde_json::json!(next));
                    let _ = h.save_config();
                    drop(h);
                    e_g.update(cx, |_, cx| cx.notify());
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(z(5.))
                        .overflow_hidden()
                        .child(
                            div()
                                .text_size(z(9.))
                                .text_color(gpui::rgb(0x9e97b0))
                                .child(if is_expanded { "▾" } else { "▸" }),
                        )
                        .child(
                            div()
                                .w(z(20.))
                                .h(z(20.))
                                .rounded(z(6.))
                                .bg(gpui::rgba(0x7c3aed44))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(z(8.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(gpui::rgb(0xe9e4f5))
                                .child(initials),
                        )
                        .child(
                            div()
                                .text_size(z(10.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(gpui::rgb(0xf5f2ff))
                                .text_ellipsis()
                                .child(gname.clone()),
                        ),
                )
                .child(
                    div()
                        .px(z(5.))
                        .py(z(1.))
                        .rounded_full()
                        .bg(if *live_total > 0 { gpui::rgba(0x22c55e33) } else { gpui::rgba(0xffffff16) })
                        .text_size(z(9.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if *live_total > 0 { gpui::rgb(0x4ade80) } else { gpui::rgb(0xb8b2c8) })
                        .child(format!("{badge_num}")),
                ),
        );
        if is_expanded {
            for (ci, (cid, cname, live_users, _scount)) in chs.iter().enumerate() {
                let cid_s = cid.to_string();
                let cid_exp = cid_s.clone();
                let is_sel = selected_id == Some(*cid);
                let is_ch_expanded = expanded_chs_raw.split(',').any(|x| x == cid_s);
                let exp_ch_copy = expanded_chs_raw.clone();
                let e_sel = cx.entity();
                let mut ch_col = div().pl(z(14.)).flex().flex_col().gap(z(2.)).child(
                    div()
                        .id(format!("dcp-vs-ch-{gi}-{ci}"))
                        .px(z(6.))
                        .py(z(4.))
                        .rounded(z(6.))
                        .bg(if is_sel { gpui::rgba(0x7c3aed55) } else { gpui::rgba(0xffffff08) })
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_between()
                        .on_click(move |_, _, cx| {
                            let mut set: std::collections::BTreeSet<String> = exp_ch_copy
                                .split(',')
                                .filter(|x| !x.is_empty())
                                .map(|x| x.to_string())
                                .collect();
                            if is_ch_expanded {
                                set.remove(&cid_exp);
                            } else {
                                set.insert(cid_exp.clone());
                            }
                            let next_chs = set.into_iter().collect::<Vec<_>>().join(",");
                            let mut h = phoenix_darkcord::host().write();
                            h.config_mut().set_value("voiceSessions", "selectedChannel", serde_json::json!(cid_s));
                            h.config_mut().set_value("voiceSessions", "expandedChannels", serde_json::json!(next_chs));
                            let _ = h.save_config();
                            drop(h);
                            e_sel.update(cx, |_, cx| cx.notify());
                        })
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(z(4.))
                                .overflow_hidden()
                                .child(
                                    div()
                                        .text_size(z(8.5))
                                        .text_color(gpui::rgb(0x9e97b0))
                                        .child(if !live_users.is_empty() && is_ch_expanded { "▾" } else { "▸" }),
                                )
                                .child(
                                    div()
                                        .text_size(z(10.))
                                        .font_weight(if is_sel { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                                        .text_color(gpui::rgb(0xe9e4f5))
                                        .text_ellipsis()
                                        .child(format!("🔊 {cname}")),
                                ),
                        )
                        .when(!live_users.is_empty(), |d| {
                            d.child(
                                div()
                                    .px(z(4.))
                                    .rounded_full()
                                    .bg(gpui::rgba(0x22c55e2c))
                                    .text_size(z(8.5))
                                    .text_color(gpui::rgb(0x4ade80))
                                    .child(format!("{}", live_users.len())),
                            )
                        }),
                );
                // Matches Electron voiceSessions: users only expand when channel row is clicked
                if is_ch_expanded {
                    for (ui, (uid, uname)) in live_users.iter().enumerate() {
                        ch_col = ch_col.child(
                            div()
                                .pl(z(12.))
                                .py(z(1.5))
                                .child(user_chip(
                                    format!("dcp-vs-lu-{gi}-{ci}-{ui}"),
                                    app,
                                    *uid,
                                    uname.clone(),
                                    16.,
                                    cx,
                                )),
                        );
                    }
                }
                tree = tree.child(ch_col);
            }
        }
    }
    if guild_rows.is_empty() {
        tree = tree.child(
            div()
                .p(z(10.))
                .text_size(z(10.5))
                .text_color(gpui::rgb(0xa8a3b8))
                .child(if active_only { "No active voice calls right now." } else { "No voice calls tracked yet." }),
        );
    }
    left = left.child(tree);

    // Build Right Main Pane (matches .vs-main)
    let mut right = div().flex_1().flex().flex_col().gap(z(8.)).min_w_0();
    let (sel_gname, sel_cname) = selected_id
        .and_then(|id| ch_meta.get(&id).map(|m| (m.1.clone(), m.2.clone())))
        .unwrap_or_else(|| (String::new(), String::new()));

    let mut cards: Vec<(String, u64, u64, bool, Vec<(u64, String, u64)>)> = Vec::new();
    if let Some(cid) = selected_id {
        if let Some(rec) = active_records.iter().find(|r| r.channel_id == cid) {
            let dur = now_unix.saturating_sub(rec.started_unix).max(1);
            let mut parts: Vec<(u64, String, u64)> = rec
                .participants
                .iter()
                .map(|uid| {
                    let un = app.users.get(&crate::model::Id(*uid)).map(|u| u.display_name.to_string()).unwrap_or_else(|| uid.to_string());
                    (*uid, un, dur)
                })
                .collect();
            if let Some(ch) = app.channels.get(&crate::model::Id(cid)) {
                for uid in &ch.voice_users {
                    let un = app.users.get(uid).map(|u| u.display_name.to_string()).unwrap_or_else(|| uid.0.to_string());
                    if !parts.iter().any(|x| x.0 == uid.0) {
                        parts.push((uid.0, un, dur));
                    }
                }
            }
            cards.push((format!("live-{cid}"), rec.started_unix, now_unix, true, parts));
        } else if let Some(ch) = app.channels.get(&crate::model::Id(cid)) {
            if !ch.voice_users.is_empty() {
                let parts: Vec<(u64, String, u64)> = ch
                    .voice_users
                    .iter()
                    .map(|uid| {
                        let un = app.users.get(uid).map(|u| u.display_name.to_string()).unwrap_or_else(|| uid.0.to_string());
                        (uid.0, un, 60)
                    })
                    .collect();
                cards.push((format!("live-{cid}"), now_unix.saturating_sub(60), now_unix, true, parts));
            }
        }
        if !active_only {
            for (hi, rec) in history.iter().rev().enumerate() {
                if rec.channel_id == cid {
                    let end = rec.ended_unix.unwrap_or(rec.started_unix);
                    let dur = end.saturating_sub(rec.started_unix).max(1);
                    let parts: Vec<(u64, String, u64)> = rec
                        .participants
                        .iter()
                        .map(|uid| {
                            let un = app.users.get(&crate::model::Id(*uid)).map(|u| u.display_name.to_string()).unwrap_or_else(|| uid.to_string());
                            (*uid, un, dur)
                        })
                        .collect();
                    cards.push((format!("hist-{cid}-{hi}"), rec.started_unix, end, false, parts));
                }
            }
        }
    }

    right = right.child(
        div()
            .flex()
            .items_center()
            .justify_between()
            .pb(z(6.))
            .border_b_1()
            .border_color(gpui::rgba(0xffffff12))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(z(1.))
                    .child(
                        div()
                            .text_size(z(12.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(gpui::rgb(0xf5f2ff))
                            .child(if sel_cname.is_empty() { "Voice Sessions".to_string() } else { format!("Voice sessions in # {sel_cname}") }),
                    )
                    .child(
                        div()
                            .text_size(z(9.5))
                            .text_color(gpui::rgb(0x9e97b0))
                            .child(if sel_gname.is_empty() {
                                format!("{} tracked history sessions", history.len())
                            } else {
                                format!("{sel_gname} · {} session(s)", cards.len())
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap(z(4.))
                    .when(selected_id.is_some(), |d| {
                        let cid_j = selected_id.unwrap_or(0);
                        let e_j = cx.entity();
                        d.child(pill_btn("dcp-vs-join-hdr", "Join VC", gpui::rgb(0x23a55a), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                            e_j.update(cx, |a, cx| {
                                a.join_voice(Some(crate::model::Id(cid_j)), cx);
                            });
                        }))
                    }),
            ),
    );

    let mut scroll = div().id("dcp-vs-right").flex().flex_col().gap(z(6.)).max_h(z(260.)).overflow_y_scroll();
    for (ci, (sess_id, start_u, end_u, is_live, parts)) in cards.iter().enumerate() {
        let is_coll = collapsed_raw.split(',').any(|x| x == sess_id);
        let dur_s = end_u.saturating_sub(*start_u).max(1);
        let max_d = parts.iter().map(|p| p.2).max().unwrap_or(dur_s).max(1);
        let sid_c = sess_id.clone();
        let coll_c = collapsed_raw.clone();
        let e_tog = cx.entity();
        let mut card = div()
            .p(z(8.))
            .rounded(z(8.))
            .bg(if *is_live { gpui::rgba(0x7c3aed22) } else { gpui::rgba(0xffffff0c) })
            .border_1()
            .border_color(if *is_live { gpui::rgba(0x7c3aed55) } else { gpui::rgba(0xffffff14) })
            .flex()
            .flex_col()
            .gap(z(6.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(z(6.))
                            .child(
                                div()
                                    .w(z(22.))
                                    .h(z(22.))
                                    .rounded(z(6.))
                                    .bg(if *is_live { gpui::rgba(0x22c55e2e) } else { gpui::rgba(0xffffff14) })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(z(10.))
                                    .text_color(if *is_live { gpui::rgb(0x4ade80) } else { gpui::rgb(0xd8d4e6) })
                                    .child("VC"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(z(5.))
                                            .text_size(z(10.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(gpui::rgb(0xf5f2ff))
                                            .child(format!(
                                                "{} → {} · {}",
                                                vs_fmt_clock(*start_u),
                                                if *is_live { "Live".to_string() } else { vs_fmt_clock(*end_u) },
                                                vs_fmt_dur(dur_s)
                                            ))
                                            .when(*is_live, |d| {
                                                d.child(
                                                    div()
                                                        .px(z(5.))
                                                        .py(z(1.))
                                                        .rounded_full()
                                                        .bg(gpui::rgba(0x22c55e33))
                                                        .text_size(z(8.))
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(gpui::rgb(0x4ade80))
                                                        .child("LIVE"),
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_size(z(9.5))
                                            .text_color(gpui::rgb(0x9e97b0))
                                            .child(format!("{} participant(s)", parts.len())),
                                    ),
                            ),
                    )
                    .child(
                        pill_btn(
                            format!("dcp-vs-col-{ci}"),
                            if is_coll { "▸" } else { "▾" },
                            gpui::rgba(0xffffff16),
                            gpui::rgb(0xe9e4f5),
                        )
                        .on_click(move |_, _, cx| {
                            let mut set: std::collections::BTreeSet<String> = coll_c
                                .split(',')
                                .filter(|x| !x.is_empty())
                                .map(|x| x.to_string())
                                .collect();
                            if set.contains(&sid_c) {
                                set.remove(&sid_c);
                            } else {
                                set.insert(sid_c.clone());
                            }
                            let next = set.into_iter().collect::<Vec<_>>().join(",");
                            let mut h = phoenix_darkcord::host().write();
                            h.config_mut().set_value("voiceSessions", "collapsedSessions", serde_json::json!(next));
                            let _ = h.save_config();
                            drop(h);
                            e_tog.update(cx, |_, cx| cx.notify());
                        }),
                    ),
            );

        if !is_coll {
            let mut body_rows = div()
                .flex()
                .flex_col()
                .gap(z(4.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(z(2.))
                        .text_size(z(8.5))
                        .text_color(gpui::rgb(0x8e88a3))
                        .child("0:00")
                        .child(vs_fmt_dur(max_d / 2))
                        .child(vs_fmt_dur(max_d)),
                );
            for (pi, (uid, uname, udur)) in parts.iter().take(12).enumerate() {
                let pct = ((*udur as f32) / (max_d as f32)).clamp(0.08, 1.0);
                body_rows = body_rows.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(z(8.))
                        .child(
                            div()
                                .w(z(118.))
                                .flex_none()
                                .min_w_0()
                                .child(user_chip(
                                    format!("dcp-vs-p-{ci}-{pi}"),
                                    app,
                                    *uid,
                                    uname.clone(),
                                    18.,
                                    cx,
                                )),
                        )
                        .child(
                            div()
                                .flex_1()
                                .h(z(8.))
                                .rounded_full()
                                .bg(gpui::rgba(0xffffff12))
                                .overflow_hidden()
                                .child(
                                    div()
                                        .w(gpui::relative(pct))
                                        .h_full()
                                        .rounded_full()
                                        .bg(if *is_live { gpui::rgb(0x8b5cf6) } else { gpui::rgb(0x6d28d9) }),
                                ),
                        )
                        .child(
                            div()
                                .w(z(44.))
                                .flex_none()
                                .text_size(z(9.5))
                                .text_color(gpui::rgb(0xb8b2c8))
                                .child(vs_fmt_dur(*udur)),
                        ),
                );
            }
            card = card.child(body_rows);
        }
        scroll = scroll.child(card);
    }
    if cards.is_empty() {
        scroll = scroll.child(
            div()
                .p(z(16.))
                .text_size(z(10.5))
                .text_color(gpui::rgb(0xa8a3b8))
                .child("No recorded sessions for this channel"),
        );
    }
    right = right.child(scroll);

    let report = format!(
        "Voice Sessions\nServers: {}\nSelected: {} #{}\nTracked active: {}\nHistory: {}",
        guild_rows.len(),
        sel_gname,
        sel_cname,
        active_records.len(),
        history.len()
    );
    let body = div()
        .flex()
        .flex_col()
        .gap(z(8.))
        .child(div().flex().flex_row().gap(z(10.)).child(left).child(right))
        .child(
            div()
                .flex()
                .justify_end()
                .gap(z(6.))
                .child(
                    pill_btn("dcp-vs-clr-h", "Clear History", gpui::rgba(0xef444428), gpui::rgb(0xfca5a5)).on_click(move |_, _, cx| {
                        phoenix_darkcord::plugins::hooks::VoiceSessionsPlugin::clear_history();
                        e_clear_hist.update(cx, |a, cx| a.parity_toast("Cleared Voice Sessions history.", cx));
                    }),
                )
                .child(
                    pill_btn("dcp-vs-copy", "Copy Summary", gpui::rgba(0xffffff16), gpui::rgb(0xf5f2ff)).on_click(move |_, _, cx| {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(report.clone()));
                        e_copy.update(cx, |a, cx| a.parity_toast("Copied Voice Sessions summary.", cx));
                    }),
                ),
        );
    let total_live: usize = guild_rows.iter().map(|g| g.2).sum();
    shell_card("dcp-vs", "Voice Sessions", Some(format!("{total_live} live")), 640., e_cl, body)
}
fn render_auto_dm(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let (msg, delay_ms, shuffle, delay_open, running) = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        (
            c.get_str("autoDM", "customMessage", ""),
            c.get_str("autoDM", "delayMs", "5000").parse::<u64>().unwrap_or(5000),
            c.get_bool("autoDM", "shuffle", false),
            c.get_bool("autoDM", "delayDropdownOpen", false),
            c.get_bool("autoDM", "running", false),
        )
    };
    let phrase_count = msg.lines().filter(|l| !l.trim().is_empty()).count();
    let e_cl = cx.entity();
    let e_dd = cx.entity();
    let e_shuf = cx.entity();
    let e_copy = cx.entity();
    let e_run = cx.entity();
    let msg_c = msg.clone();
    let msg_edit = msg.clone();
    let delays: [u64; 8] = [2000, 3000, 5000, 8000, 10000, 15000, 20000, 30000];
    let body = div()
        .flex()
        .flex_col()
        .gap(z(8.))
        .child(
            div()
                .p(z(8.))
                .rounded(z(10.))
                .bg(gpui::rgba(0xffffff10))
                .text_size(z(11.))
                .text_color(gpui::rgb(0xd8d4e6))
                .child(if msg.is_empty() { "Write your phrases here, one per line...".to_string() } else { msg }),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .text_size(z(10.))
                .child(
                    div()
                        .text_color(gpui::rgb(0xa8a3b8))
                        .child(format!("{phrase_count} phrase(s) queued · {}s delay", delay_ms / 1000)),
                )
                .child(
                    div()
                        .text_color(if running { gpui::rgb(0x3ba55c) } else { gpui::rgb(0x8e86a0) })
                        .child(if running { "Running" } else { "Stopped" }),
                ),
        )
        .child(
            div()
                .id("dcp-adm-dd")
                .px(z(10.))
                .py(z(6.))
                .rounded(z(8.))
                .bg(gpui::rgba(0xffffff14))
                .border_1()
                .border_color(gpui::rgba(0xffffff24))
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_between()
                .on_click(move |_, _, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    let next = !h.config().get_bool("autoDM", "delayDropdownOpen", false);
                    h.config_mut().set_value("autoDM", "delayDropdownOpen", serde_json::json!(next));
                    let _ = h.save_config();
                    drop(h);
                    e_dd.update(cx, |_, cx| cx.notify());
                })
                .child(div().text_size(z(11.)).text_color(gpui::rgb(0xf5f2ff)).child(format!("Delay: {}s (Choose a delay)", delay_ms / 1000)))
                .child(div().text_size(z(10.)).text_color(gpui::rgb(0xc4bdd6)).child(if delay_open { "▴" } else { "▾" })),
        )
        .when(delay_open, |d| {
            d.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(z(5.))
                    .p(z(6.))
                    .rounded(z(8.))
                    .bg(gpui::rgba(0x14101f))
                    .children(delays.into_iter().map(|ms| {
                        let is_sel = delay_ms == ms;
                        let e_d = cx.entity();
                        pill_btn(
                            format!("dcp-adm-d-{ms}"),
                            format!("{}s", ms / 1000),
                            if is_sel { gpui::rgb(0x7c3aed) } else { gpui::rgba(0xffffff16) },
                            gpui::rgb(0xffffff),
                        )
                        .on_click(move |_, _, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            h.config_mut().set_value("autoDM", "delayMs", serde_json::json!(ms.to_string()));
                            h.config_mut().set_value("autoDM", "delayDropdownOpen", serde_json::json!(false));
                            let _ = h.save_config();
                            drop(h);
                            e_d.update(cx, |a, cx| {
                                a.parity_toast(format!("Auto DM delay set to {}s.", ms / 1000), cx);
                                cx.notify();
                            });
                        })
                    })),
            )
        })
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(z(6.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(z(6.))
                        .child(
                            pill_btn(
                                "dcp-adm-start",
                                if running { "Stop" } else { "Start" },
                                if running { gpui::rgb(0xed4245) } else { gpui::rgb(0x3ba55c) },
                                gpui::rgb(0xffffff),
                            )
                            .on_click(move |_, _, cx| {
                                if !running && phrase_count == 0 {
                                    e_run.update(cx, |a, cx| {
                                        a.parity_toast("Add at least one phrase before starting Auto DM.", cx);
                                    });
                                    return;
                                }
                                let next = !running;
                                let mut h = phoenix_darkcord::host().write();
                                h.config_mut().set_value("autoDM", "running", serde_json::json!(next));
                                let _ = h.save_config();
                                drop(h);
                                e_run.update(cx, |a, cx| {
                                    if next {
                                        a.parity_toast(format!("Auto DM started ({}s delay, {phrase_count} phrases).", delay_ms / 1000), cx);
                                    } else {
                                        a.parity_toast("Auto DM stopped.", cx);
                                    }
                                    cx.notify();
                                });
                            }),
                        )
                        .child(
                            pill_btn(
                                "dcp-adm-shuf",
                                if shuffle { "Shuffle: ON" } else { "Shuffle: OFF" },
                                if shuffle { gpui::rgb(0x7c3aed) } else { gpui::rgba(0xffffff16) },
                                gpui::rgb(0xffffff),
                            )
                            .on_click(move |_, _, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let next = !h.config().get_bool("autoDM", "shuffle", false);
                                h.config_mut().set_value("autoDM", "shuffle", serde_json::json!(next));
                                let _ = h.save_config();
                                drop(h);
                                e_shuf.update(cx, |_, cx| cx.notify());
                            }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(z(6.))
                        .child(
                            pill_btn("dcp-adm-edit", "Edit Phrases", gpui::rgb(0x4c1d95), gpui::rgb(0xffffff))
                                .on_click(move |_, _, _cx| {
                                    let cur = msg_edit.clone();
                                    crate::actions::open_modal(
                                        crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                                            title: gpui::SharedString::from("Auto DM Phrases"),
                                            subtitle: Some(gpui::SharedString::from("Write your phrases here, one per line.")),
                                            fields: vec![crate::ui::modals::Field::new("Phrases".into(), "Line 1\nLine 2...".into(), cur).rows(4)],
                                            choices: Vec::new(),
                                            choice: None,
                                            check: None,
                                            submit: gpui::SharedString::from("Save"),
                                            danger: false,
                                            preview: None,
                                            width: 420.,
                                            on_submit: std::rc::Rc::new(move |a, vals, _, cx| {
                                                let t = vals.first().map(|s| s.trim().to_string()).unwrap_or_default();
                                                let mut h = phoenix_darkcord::host().write();
                                                h.config_mut().set_value("autoDM", "customMessage", serde_json::json!(t));
                                                let _ = h.save_config();
                                                drop(h);
                                                crate::actions::close_modal();
                                                a.parity_toast("Saved Auto DM phrases.", cx);
                                                cx.notify();
                                            }),
                                        }),
                                        None,
                                    );
                                }),
                        )
                        .child(
                            pill_btn("dcp-adm-copy", "Copy", gpui::rgba(0xffffff16), gpui::rgb(0xf5f2ff))
                                .on_click(move |_, _, cx| {
                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(msg_c.clone()));
                                    e_copy.update(cx, |a, cx| a.parity_toast("Copied Auto DM phrases.", cx));
                                }),
                        ),
                ),
        );
    let badge = if running {
        format!("LIVE · {}s", delay_ms / 1000)
    } else {
        format!("{}s", delay_ms / 1000)
    };
    shell_card("dcp-autodm", "Auto DM", Some(badge), 370., e_cl, body)
}

fn render_friend_dm(app: &PhoenixApp, cx: &mut Context<PhoenixApp>) -> AnyElement {
    let (draft, delay_ms, excluded, excl_open, running) = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        (
            c.get_str("friendDM", "draftMessage", ""),
            c.get_str("friendDM", "delayMs", "5000").parse::<u64>().unwrap_or(5000),
            c.get_string_list("friendDM", "excludedFriends"),
            c.get_bool("friendDM", "excludeDropdownOpen", false),
            c.get_bool("friendDM", "running", false),
        )
    };
    let e_cl = cx.entity();
    let e_dd = cx.entity();
    let e_clr = cx.entity();
    let e_copy = cx.entity();
    let e_run = cx.entity();
    let draft_c = draft.clone();
    let draft_edit = draft.clone();
    let draft_has_text = !draft.trim().is_empty();
    let delays: [u64; 8] = [2000, 3000, 5000, 8000, 10000, 15000, 20000, 30000];

    let mut friend_rows: Vec<(String, String)> = app
        .nav
        .relationships
        .iter()
        .filter(|r| r.kind == crate::ui::home::data::RelationshipKind::Friend)
        .map(|r| {
            let name = app
                .users
                .get(&r.user)
                .map(|u| u.display_name.to_string())
                .unwrap_or_else(|| format!("User {}", r.user.0));
            (r.user.0.to_string(), name)
        })
        .collect();
    friend_rows.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
    let total_friends = friend_rows.len();
    let excluded_count = friend_rows.iter().filter(|(id, _)| excluded.contains(id)).count();
    let eligible_count = total_friends.saturating_sub(excluded_count);
    let sample_name = friend_rows
        .iter()
        .find(|(id, _)| !excluded.contains(id))
        .map(|(_, n)| n.clone())
        .unwrap_or_else(|| "friend".to_string());
    let has_mention_token = draft.contains("@user");
    let preview_text = if has_mention_token {
        draft.replace("@user", &format!("@{sample_name}"))
    } else {
        String::new()
    };

    let body = div()
        .flex()
        .flex_col()
        .gap(z(8.))
        .child(
            div()
                .id("dcp-fdm-excl-dd")
                .px(z(10.))
                .py(z(6.))
                .rounded(z(8.))
                .bg(gpui::rgba(0xffffff14))
                .border_1()
                .border_color(gpui::rgba(0xffffff24))
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_between()
                .on_click(move |_, _, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    let next = !h.config().get_bool("friendDM", "excludeDropdownOpen", false);
                    h.config_mut().set_value("friendDM", "excludeDropdownOpen", serde_json::json!(next));
                    let _ = h.save_config();
                    drop(h);
                    e_dd.update(cx, |_, cx| cx.notify());
                })
                .child(
                    div()
                        .text_size(z(11.))
                        .text_color(gpui::rgb(0xf5f2ff))
                        .child(format!("Exclude friends... ({excluded_count} excluded · {eligible_count} eligible)")),
                )
                .child(div().text_size(z(10.)).text_color(gpui::rgb(0xc4bdd6)).child(if excl_open { "▴" } else { "▾" })),
        )
        .when(excl_open, |d| {
            let mut list = div().id("dcp-fdm-excl-list").flex().flex_col().gap(z(3.)).max_h(z(140.)).overflow_y_scroll().p(z(4.)).rounded(z(8.)).bg(gpui::rgba(0x14101f));
            if friend_rows.is_empty() {
                list = list.child(
                    div()
                        .px(z(8.))
                        .py(z(6.))
                        .text_size(z(10.5))
                        .text_color(gpui::rgb(0x8e86a0))
                        .child("No friends found in relationships."),
                );
            } else {
                for (i, (fid, fname)) in friend_rows.into_iter().enumerate() {
                    let checked = excluded.contains(&fid);
                    let fid_t = fid.clone();
                    let e_tg = cx.entity();
                    list = list.child(
                        div()
                            .id(format!("dcp-fdm-f-{i}"))
                            .px(z(8.))
                            .py(z(4.))
                            .rounded(z(6.))
                            .bg(if checked { gpui::rgba(0x7c3aed55) } else { gpui::rgba(0xffffff0a) })
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_between()
                            .on_click(move |_, _, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let mut ex = h.config().get_string_list("friendDM", "excludedFriends");
                                if ex.contains(&fid_t) {
                                    ex.retain(|x| x != &fid_t);
                                } else {
                                    ex.push(fid_t.clone());
                                }
                                h.config_mut().set_value("friendDM", "excludedFriends", serde_json::json!(ex));
                                let _ = h.save_config();
                                drop(h);
                                e_tg.update(cx, |_, cx| cx.notify());
                            })
                            .child(user_chip(format!("dcp-fdm-u-{i}"), app, fid.parse::<u64>().unwrap_or(0), fname, 20., cx))
                            .child(div().text_size(z(10.)).text_color(gpui::rgb(if checked { 0xc084fc } else { 0x6b647d })).child(if checked { "EXCL" } else { "○" })),
                    );
                }
            }
            d.child(list)
        })
        .child(
            div()
                .p(z(8.))
                .rounded(z(10.))
                .bg(gpui::rgba(0xffffff10))
                .text_size(z(11.))
                .text_color(gpui::rgb(0xd8d4e6))
                .child(if draft.is_empty() { "Write your message here... Use @user to mention the recipient.".to_string() } else { draft }),
        )
        .when(!preview_text.is_empty(), |d| {
            d.child(
                div()
                    .px(z(8.))
                    .py(z(4.))
                    .rounded(z(6.))
                    .bg(gpui::rgba(0x7c3aed22))
                    .text_size(z(10.5))
                    .text_color(gpui::rgb(0xd8ccf5))
                    .child(format!("Preview: {preview_text}")),
            )
        })
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .text_size(z(10.))
                .child(
                    div()
                        .text_color(gpui::rgb(0xa8a3b8))
                        .child(format!("Delay: {}s (2s – 30s) · {eligible_count} of {total_friends} friends", delay_ms / 1000)),
                )
                .child(
                    div()
                        .text_color(if running { gpui::rgb(0x3ba55c) } else { gpui::rgb(0x8e86a0) })
                        .child(if running { "Running" } else { "Stopped" }),
                ),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(z(5.))
                .children(delays.into_iter().map(|ms| {
                    let is_sel = delay_ms == ms;
                    let e_d = cx.entity();
                    pill_btn(
                        format!("dcp-fdm-d-{ms}"),
                        format!("{}s", ms / 1000),
                        if is_sel { gpui::rgb(0x7c3aed) } else { gpui::rgba(0xffffff16) },
                        gpui::rgb(0xffffff),
                    )
                    .on_click(move |_, _, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        h.config_mut().set_value("friendDM", "delayMs", serde_json::json!(ms.to_string()));
                        let _ = h.save_config();
                        drop(h);
                        e_d.update(cx, |a, cx| {
                            a.parity_toast(format!("Friend DM delay set to {}s.", ms / 1000), cx);
                            cx.notify();
                        });
                    })
                })),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(z(6.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(z(6.))
                        .child(
                            pill_btn(
                                "dcp-fdm-start",
                                if running { "Stop" } else { "Start" },
                                if running { gpui::rgb(0xed4245) } else { gpui::rgb(0x3ba55c) },
                                gpui::rgb(0xffffff),
                            )
                            .on_click(move |_, _, cx| {
                                if !running && !draft_has_text {
                                    e_run.update(cx, |a, cx| {
                                        a.parity_toast("Write a Friend DM message before starting.", cx);
                                    });
                                    return;
                                }
                                if !running && eligible_count == 0 {
                                    e_run.update(cx, |a, cx| {
                                        a.parity_toast("No eligible friends selected (check exclusions).", cx);
                                    });
                                    return;
                                }
                                let next = !running;
                                let mut h = phoenix_darkcord::host().write();
                                h.config_mut().set_value("friendDM", "running", serde_json::json!(next));
                                let _ = h.save_config();
                                drop(h);
                                e_run.update(cx, |a, cx| {
                                    if next {
                                        a.parity_toast(format!("Friend DM started ({eligible_count} friends, {}s delay).", delay_ms / 1000), cx);
                                    } else {
                                        a.parity_toast("Friend DM stopped.", cx);
                                    }
                                    cx.notify();
                                });
                            }),
                        )
                        .when(!excluded.is_empty(), |d| {
                            d.child(
                                pill_btn("dcp-fdm-clr", "Clear Excl", gpui::rgb(0xda373c), gpui::rgb(0xffffff))
                                    .on_click(move |_, _, cx| {
                                        let mut h = phoenix_darkcord::host().write();
                                        h.config_mut().set_value("friendDM", "excludedFriends", serde_json::json!(Vec::<String>::new()));
                                        let _ = h.save_config();
                                        drop(h);
                                        e_clr.update(cx, |a, cx| {
                                            a.parity_toast("Cleared excluded friends list.", cx);
                                            cx.notify();
                                        });
                                    }),
                            )
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(z(6.))
                        .child(
                            pill_btn("dcp-fdm-edit", "Edit Message", gpui::rgb(0x4c1d95), gpui::rgb(0xffffff))
                                .on_click(move |_, _, _cx| {
                                    let cur = draft_edit.clone();
                                    crate::actions::open_modal(
                                        crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                                            title: gpui::SharedString::from("Friend DM Message"),
                                            subtitle: Some(gpui::SharedString::from("Use @user to mention the recipient (friends-only).")),
                                            fields: vec![crate::ui::modals::Field::new("Message".into(), "Write your message here...".into(), cur).rows(3)],
                                            choices: Vec::new(),
                                            choice: None,
                                            check: None,
                                            submit: gpui::SharedString::from("Save"),
                                            danger: false,
                                            preview: None,
                                            width: 420.,
                                            on_submit: std::rc::Rc::new(move |a, vals, _, cx| {
                                                let t = vals.first().map(|s| s.trim().to_string()).unwrap_or_default();
                                                let mut h = phoenix_darkcord::host().write();
                                                h.config_mut().set_value("friendDM", "draftMessage", serde_json::json!(t));
                                                let _ = h.save_config();
                                                drop(h);
                                                crate::actions::close_modal();
                                                a.parity_toast("Saved Friend DM message.", cx);
                                                cx.notify();
                                            }),
                                        }),
                                        None,
                                    );
                                }),
                        )
                        .child(
                            pill_btn("dcp-fdm-copy", "Copy", gpui::rgba(0xffffff16), gpui::rgb(0xf5f2ff))
                                .on_click(move |_, _, cx| {
                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(draft_c.clone()));
                                    e_copy.update(cx, |a, cx| a.parity_toast("Copied Friend DM draft.", cx));
                                }),
                        ),
                ),
        );
    let badge = if running {
        format!("{eligible_count} LIVE")
    } else {
        "FRIENDS ONLY".to_string()
    };
    shell_card("dcp-frienddm", "Friend DM", Some(badge), 400., e_cl, body)
}

fn render_extras(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let (fm, fd, follow_id) = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        (
            phoenix_darkcord::plugins::hooks::FakeDeafenMutePlugin::fake_mute(c),
            phoenix_darkcord::plugins::hooks::FakeDeafenMutePlugin::fake_deafen(c),
            phoenix_darkcord::plugins::hooks::FakeDeafenMutePlugin::follow_user_id(c),
        )
    };
    let e_cl = cx.entity();
    let e_fm = cx.entity();
    let e_fd = cx.entity();
    let e_uf = cx.entity();
    let body = div()
        .flex()
        .flex_col()
        .gap(z(8.))
        .child(
            div()
                .flex()
                .gap(z(6.))
                .child(
                    pill_btn(
                        "dcp-ex-fm",
                        if fm { "Fake Mute: ON" } else { "Fake Mute: OFF" },
                        if fm { gpui::rgb(0xda373c) } else { gpui::rgba(0xffffff16) },
                        gpui::rgb(0xffffff),
                    )
                    .on_click(move |_, _, cx| {
                        let next = {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = phoenix_darkcord::plugins::hooks::FakeDeafenMutePlugin::fake_mute(h.config());
                            h.config_mut().set_value("FakeDeafenMute", "fakeMute", serde_json::json!(!cur));
                            h.set_enabled("FakeDeafenMute", true);
                            let _ = h.save_config();
                            !cur
                        };
                        e_fm.update(cx, |a, cx| {
                            crate::voice::sync_self_state(a);
                            a.parity_toast(if next { "Fake Mute: ON" } else { "Fake Mute: OFF" }, cx);
                            cx.notify();
                        });
                    }),
                )
                .child(
                    pill_btn(
                        "dcp-ex-fd",
                        if fd { "Fake Deafen: ON" } else { "Fake Deafen: OFF" },
                        if fd { gpui::rgb(0xda373c) } else { gpui::rgba(0xffffff16) },
                        gpui::rgb(0xffffff),
                    )
                    .on_click(move |_, _, cx| {
                        let next = {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = phoenix_darkcord::plugins::hooks::FakeDeafenMutePlugin::fake_deafen(h.config());
                            h.config_mut().set_value("FakeDeafenMute", "fakeDeafen", serde_json::json!(!cur));
                            h.set_enabled("FakeDeafenMute", true);
                            let _ = h.save_config();
                            !cur
                        };
                        e_fd.update(cx, |a, cx| {
                            crate::voice::sync_self_state(a);
                            a.parity_toast(if next { "Fake Deafen: ON" } else { "Fake Deafen: OFF" }, cx);
                            cx.notify();
                        });
                    }),
                ),
        )
        .child(
            div()
                .p(z(8.))
                .rounded(z(10.))
                .bg(gpui::rgba(0xffffff10))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(z(11.))
                        .text_color(gpui::rgb(0xd8d4e6))
                        .child(if follow_id.is_empty() { "Follow in VC: inactive".to_string() } else { format!("Following ID: {follow_id}") }),
                )
                .when(!follow_id.is_empty(), |d| {
                    d.child(
                        pill_btn("dcp-ex-uf", "Stop", gpui::rgb(0xda373c), gpui::rgb(0xffffff))
                            .on_click(move |_, _, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                phoenix_darkcord::plugins::hooks::FakeDeafenMutePlugin::set_follow_user_id(h.config_mut(), "");
                                let _ = h.save_config();
                                drop(h);
                                e_uf.update(cx, |a, cx| {
                                    a.parity_toast("Stopped following user in VC.", cx);
                                    cx.notify();
                                });
                            }),
                    )
                }),
        );
    shell_card("dcp-extras", "Extra's", None, 320., e_cl, body)
}

fn render_account_panel(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let items: [(&'static str, &'static str); 8] = [
        ("accountPanelServerProfile", "Server Profile"),
        ("autoUnmute", "Auto Unmute"),
        ("customProfile", "Custom Profile"),
        ("silentTyping", "Silent Typing"),
        ("autoAFK", "Auto AFK"),
        ("noTrack", "Disable Telemetry"),
        ("antiMoveDeco", "AntiMove&Deco"),
        ("stealthMode", "Stealth Mode"),
    ];
    let e_cl = cx.entity();
    let mut rows = div().flex().flex_col().gap(z(5.));
    for (pid, label) in items {
        let is_on = {
            let h = phoenix_darkcord::host().read();
            if pid == "stealthMode" {
                h.config().get_bool("stealthMode", "active", false)
            } else {
                h.config().is_enabled(pid)
            }
        };
        let e_t = cx.entity();
        rows = rows.child(
            div()
                .w_full()
                .px(z(8.))
                .py(z(6.))
                .rounded(z(8.))
                .bg(gpui::rgba(0xffffff10))
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_size(z(12.)).text_color(gpui::rgb(0xf5f2ff)).child(label))
                .child(
                    pill_btn(
                        format!("dcp-ap-{pid}"),
                        if is_on { "ON" } else { "OFF" },
                        if is_on { gpui::rgb(0x7c3aed) } else { gpui::rgba(0xffffff1a) },
                        gpui::rgb(0xffffff),
                    )
                    .on_click(move |_, _, cx| {
                        let next = {
                            let mut h = phoenix_darkcord::host().write();
                            if pid == "stealthMode" {
                                let n = !h.config().get_bool("stealthMode", "active", false);
                                h.config_mut().set_value("stealthMode", "active", serde_json::json!(n));
                                let _ = h.save_config();
                                n
                            } else {
                                let n = !h.config().is_enabled(pid);
                                h.set_enabled(pid, n);
                                let _ = h.save_config();
                                n
                            }
                        };
                        e_t.update(cx, |a, cx| {
                            a.parity_toast(format!("{label}: {}", if next { "ON" } else { "OFF" }), cx);
                            cx.notify();
                        });
                    }),
                ),
        );
    }
    shell_card("dcp-acct", "DARKCORD Account Panel", None, 330., e_cl, rows)
}

fn render_backpack(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let all_btns: Vec<(&'static str, &'static str, &'static str, Option<Popout>)> = vec![
        ("autoDM", "Auto DM", "✉️", Some(Popout::AutoDm)),
        ("friendDM", "Friend DM", "👥", Some(Popout::FriendDm)),
        ("voiceSessions", "Voice Sessions", "🎙️", Some(Popout::VoiceSessions)),
        ("soundcord", "Darko's Music Tool", "🎵", Some(Popout::Music)),
        ("autoCorrect", "Auto Correct", "✍️", None),
        ("autoReply", "Auto Reply", "↩️", None),
        ("autoResponder", "Auto Responder", "🤖", None),
        ("fakeDM", "Fake DM", "🎭", Some(Popout::FakeDm)),
        ("gifConvertor", "GIF Convertor", "🎞️", None),
        ("selfDestruct", "Self Destruct", "💣", None),
        ("streamProof", "Stream Proof", "🛡️", None),
        ("translate", "Translate", "🌐", None),
        ("ClientDiagnostics", "Client Diagnostics", "🩺", Some(Popout::Toolbox)),
        ("bigFileUpload", "Big File Upload", "📦", None),
        ("prevNames", "Previous Names", "🏷️", Some(Popout::PrevNames)),
        ("saveThem", "SaveThem", "💾", Some(Popout::SaveThem)),
        ("SecureBookmarks", "Secure Bookmarks", "🔖", Some(Popout::SecureBookmarks)),
        ("bulkFriendRemove", "Bulk Friend Remove", "🧹", Some(Popout::BulkFriendRemove)),
        ("inRole", "InRole", "🎖️", Some(Popout::InRole)),
        ("loginWithToken", "Login With Token", "🔑", Some(Popout::LoginWithToken)),
        ("customStream", "Custom Stream", "📺", Some(Popout::CustomStream)),
        ("spatialAudio", "Spatial Audio", "🎧", Some(Popout::SpatialAudio)),
        ("voiceMessages", "Voice Messages", "🔊", Some(Popout::VoiceMessages)),
        ("voiceDictation", "Voice Dictation", "🗣️", Some(Popout::VoiceDictation)),
        ("doubleCall", "Double Call", "📞", Some(Popout::DoubleCall)),
        ("sendTrail", "Send Trail", "🧭", Some(Popout::SendTrail)),
        ("detectBlock", "Detect Block", "🚨", Some(Popout::DetectBlock)),
        ("messageLogger", "Message Logger", "🗂️", Some(Popout::MessageLogger)),
        ("lockGroup", "Lock Group", "🔒", Some(Popout::LockGroup)),
        ("cancelFriendRequest", "Cancel Friend Request", "🚫", Some(Popout::CancelFriendRequest)),
        ("compactMode", "Compact Mode", "📐", Some(Popout::CompactMode)),
        ("createTheme", "Create Theme", "🎨", Some(Popout::CreateTheme)),
        ("hypeSquadChanger", "HypeSquad Changer", "🏆", Some(Popout::HypeSquadChanger)),
        ("iconViewer", "Icon Viewer", "🖼️", Some(Popout::IconViewer)),
        ("macOsButtons", "macOS Buttons", "🍎", Some(Popout::MacOsButtons)),
        ("liveWallpaper", "Live Wallpaper", "✨", Some(Popout::LiveWallpaper)),
        ("memberCount", "Member Count", "🔢", Some(Popout::MemberCount)),
        ("resetTheServer", "Reset the Server", "🗑️", Some(Popout::ResetTheServer)),
        ("serverCloner", "Server Cloner", "🏗️", Some(Popout::ServerCloner)),
        ("serverUserMessager", "Server User Messager", "💬", Some(Popout::ServerUserMessager)),
        ("darkcordTutorial", "DARKCORD Tutorial", "📘", Some(Popout::DarkcordTutorial)),
        ("equicordHelper", "Equicord Helper", "🧩", Some(Popout::EquicordHelper)),
        ("doubleEmoji", "Double Emoji", "😄", Some(Popout::DoubleEmoji)),
        ("ghostClient", "Ghost Client", "👻", Some(Popout::GhostClient)),
        ("fakePerm", "FakePerm", "👑", Some(Popout::FakePerm)),
        ("fastDiscord", "Fast Discord", "⚡", Some(Popout::FastDiscord)),
        ("nsfwGateBypass", "NSFW Gate Bypass", "🔞", Some(Popout::NsfwGateBypass)),
        ("optimisations", "Optimisations", "🚀", Some(Popout::Optimisations)),
        ("qxChat", "QX Chat", "💭", Some(Popout::QxChat)),
        ("showHiddenChannels", "Show Hidden Channels", "👁️", Some(Popout::ShowHiddenChannels)),
        ("SmoothType", "SmoothType", "⌨️", Some(Popout::SmoothType)),
    ];
    let (flags, packed_list): (Vec<bool>, Vec<String>) = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        let f = all_btns.iter().map(|(id, _, _, _)| c.is_enabled(id)).collect();
        let pk = c.get_string_list("backpack", "packedButtons");
        (f, pk)
    };
    let e_cl = cx.entity();
    // Icon-only 42x42 grid tray — 100% unique icons (0 duplicates), names on hover tooltips
    let mut grid = div()
        .id("dcp-bp-grid")
        .flex()
        .flex_wrap()
        .gap(z(8.))
        .justify_start()
        .max_h(z(280.))
        .overflow_y_scroll();
    for ((pid, label, glyph, target_pop), is_on) in all_btns.iter().copied().zip(flags.iter().copied()) {
        let e_on = cx.entity();
        let e_pop = cx.entity();
        let e_rclick = cx.entity();
        let is_packed = packed_list.iter().any(|x| x == pid);
        let state_lbl = if is_packed { "Right-click: Remove from bar/unpack" } else { "Right-click: Pin in Backpack" };
        let tip_txt = if target_pop.is_some() {
            format!("{label} (Open · {state_lbl})")
        } else {
            format!("{label} ({} · {state_lbl})", if is_on { "ON" } else { "OFF" })
        };
        grid = grid.child(
            div()
                .id(format!("dcp-bp-icon-{pid}"))
                .w(z(42.))
                .h(z(42.))
                .rounded(z(10.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .bg(if is_on { gpui::rgba(0x7c3aed99) } else { gpui::rgba(0xffffff12) })
                .border_1()
                .border_color(if is_on { gpui::rgb(0xc084fc) } else { gpui::rgba(0xffffff1e) })
                .hover(|s| s.bg(gpui::rgba(0x7c3aedcc)).border_color(gpui::rgb(0xe9d5ff)))
                .tooltip(crate::ui::tooltip::tip(gpui::SharedString::from(tip_txt)))
                .child(
                    div()
                        .text_size(z(18.))
                        .line_height(z(18.))
                        .child(glyph),
                )
                .on_mouse_down(gpui::MouseButton::Right, move |_, _, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    let mut cur = h.config().get_string_list("backpack", "packedButtons");
                    let msg = if let Some(pos) = cur.iter().position(|x| x == pid) {
                        cur.remove(pos);
                        format!("Removed {label} from Backpack.")
                    } else {
                        cur.push(pid.to_string());
                        format!("Added {label} to Backpack.")
                    };
                    h.config_mut().set_value("backpack", "packedButtons", serde_json::json!(cur));
                    let _ = h.save_config();
                    drop(h);
                    e_rclick.update(cx, |a, cx| {
                        a.parity_toast(msg, cx);
                        cx.notify();
                    });
                })
                .on_click(move |_, _, cx| {
                    if let Some(pop) = target_pop {
                        toggle(pop);
                        e_pop.update(cx, |_, cx| cx.notify());
                        return;
                    }
                    let next = {
                        let mut h = phoenix_darkcord::host().write();
                        let n = !h.config().is_enabled(pid);
                        h.set_enabled(pid, n);
                        let _ = h.save_config();
                        n
                    };
                    e_on.update(cx, |a, cx| {
                        a.parity_toast(format!("{label}: {}", if next { "ON" } else { "OFF" }), cx);
                        cx.notify();
                    });
                }),
        );
    }
    shell_card("dcp-backpack", "Backpack", Some(format!("{} tools", all_btns.len())), 340., e_cl, grid)
}

// ─── FakeDM (1:1 clone of src/darkcordplugins/fakeDM/index.tsx) ──────────────
#[derive(Clone)]
struct FakeDmState {
    mode: u8, // 0 = Message, 1 = Call
    sender_id: u64,
    caller_id: u64,
    receiver_id: u64,
    call_missed: bool,
    call_duration_min: u32,
    draft_text: String,
    date_str: String, // "YYYY-MM-DD HH:MM"
    status: Option<(String, bool)>,
    id_counter: u64,
}

fn fake_dm_now_str() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M").to_string()
}

fn fake_dm_state() -> &'static Mutex<FakeDmState> {
    static ST: OnceLock<Mutex<FakeDmState>> = OnceLock::new();
    ST.get_or_init(|| {
        Mutex::new(FakeDmState {
            mode: 0,
            sender_id: 0,
            caller_id: 0,
            receiver_id: 0,
            call_missed: false,
            call_duration_min: 5,
            draft_text: String::new(),
            date_str: fake_dm_now_str(),
            status: None,
            id_counter: 0,
        })
    })
}

fn fake_dm_storage_path() -> std::path::PathBuf {
    phoenix_darkcord::darkcord_data_dir().join("fakedm_fakes.json")
}

fn fake_dm_load_persisted() -> Vec<serde_json::Value> {
    let p = fake_dm_storage_path();
    let Ok(raw) = std::fs::read_to_string(&p) else { return Vec::new() };
    serde_json::from_str::<Vec<serde_json::Value>>(&raw).unwrap_or_default()
}

fn fake_dm_save_persisted(items: &[serde_json::Value]) {
    let p = fake_dm_storage_path();
    if let Some(parent) = p.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(s) = serde_json::to_string_pretty(items) {
        let _ = std::fs::write(p, s);
    }
}

fn fake_dm_parse_ms(s: &str) -> Option<i64> {
    let norm = s.trim().replace('T', " ");
    if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(&norm, "%Y-%m-%d %H:%M") {
        use chrono::TimeZone;
        if let Some(ldt) = chrono::Local.from_local_datetime(&dt).single() {
            return Some(ldt.timestamp_millis());
        }
        return Some(dt.and_utc().timestamp_millis());
    }
    if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(&norm, "%Y-%m-%d %H:%M:%S") {
        use chrono::TimeZone;
        if let Some(ldt) = chrono::Local.from_local_datetime(&dt).single() {
            return Some(ldt.timestamp_millis());
        }
        return Some(dt.and_utc().timestamp_millis());
    }
    None
}

fn fake_dm_unique_snowflake(ms: i64, offset: u64) -> u64 {
    let discord_epoch: i64 = 1_420_070_400_000;
    let rel = (ms - discord_epoch).max(0) as u64;
    (rel << 22) | (offset % 4096)
}

fn fake_dm_random_sec_offset() -> i64 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(17);
    (1 + (nanos % 59)) as i64
}

fn fake_dm_advance_minute(date_str: &str) -> String {
    if let Some(ms) = fake_dm_parse_ms(date_str) {
        let next_ms = ms + 60_000;
        if let Some(dt) = chrono::DateTime::from_timestamp_millis(next_ms) {
            return dt.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string();
        }
    }
    fake_dm_now_str()
}

fn fake_dm_insert_message(a: &mut PhoenixApp, ch_id: crate::model::Id, msg: crate::model::Message) {
    let mut entry = a.messages.remove(&ch_id).unwrap_or_default();
    if entry.msgs.iter().any(|m| m.id == msg.id) {
        a.messages.insert(ch_id, entry);
        return;
    }
    let pos = entry.msgs.iter().position(|m| m.id.0 > msg.id.0).unwrap_or(entry.msgs.len());
    let prev = pos.checked_sub(1).and_then(|p| entry.msgs.get(p));
    let rendered = a.render_msg(&msg, prev);
    entry.msgs.insert(pos, msg);
    entry.rendered.insert(pos, rendered);
    if pos + 1 < entry.msgs.len() {
        let next_r = a.render_msg(&entry.msgs[pos + 1], Some(&entry.msgs[pos]));
        entry.rendered[pos + 1] = next_r;
    }
    let len = entry.msgs.len();
    a.messages.insert(ch_id, entry);
    if a.sel.channel == Some(ch_id) {
        a.lists.message_list.reset(len + 1);
    }
}

fn fake_dm_clear_channel(a: &mut PhoenixApp, ch_id: crate::model::Id) -> usize {
    let ch_str = ch_id.0.to_string();
    let all = fake_dm_load_persisted();
    let mut ids_to_remove = std::collections::HashSet::<u64>::new();
    let mut remaining = Vec::new();
    for item in all {
        if item.get("channelId").and_then(|v| v.as_str()) == Some(ch_str.as_str()) {
            if let Some(id_val) = item.get("snowflakeId").and_then(|v| v.as_str()).and_then(|s| s.parse::<u64>().ok()) {
                ids_to_remove.insert(id_val);
            }
        } else {
            remaining.push(item);
        }
    }
    let deleted = ids_to_remove.len();
    fake_dm_save_persisted(&remaining);
    if !ids_to_remove.is_empty() {
        if let Some(mut entry) = a.messages.remove(&ch_id) {
            let mut keep_m = Vec::with_capacity(entry.msgs.len());
            let mut keep_r = Vec::with_capacity(entry.rendered.len());
            for (m, r) in entry.msgs.drain(..).zip(entry.rendered.drain(..)) {
                if !ids_to_remove.contains(&m.id.0) {
                    keep_m.push(m);
                    keep_r.push(r);
                }
            }
            entry.msgs = keep_m;
            entry.rendered = keep_r;
            let len = entry.msgs.len();
            a.messages.insert(ch_id, entry);
            if a.sel.channel == Some(ch_id) {
                a.lists.message_list.reset(len + 1);
            }
        }
    }
    deleted
}

fn fake_dm_restore_channel(a: &mut PhoenixApp, ch_id: crate::model::Id) -> usize {
    let ch_str = ch_id.0.to_string();
    let persisted = fake_dm_load_persisted();
    let mut count = 0usize;
    for item in persisted {
        if item.get("channelId").and_then(|v| v.as_str()) != Some(ch_str.as_str()) {
            continue;
        }
        let kind_str = item.get("type").and_then(|v| v.as_str()).unwrap_or("message");
        let Some(sf_id) = item.get("snowflakeId").and_then(|v| v.as_str()).and_then(|s| s.parse::<u64>().ok()) else { continue };
        let ts_ms = item
            .get("timestamp")
            .and_then(|v| v.as_str())
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
            .map(|dt| dt.timestamp_millis())
            .unwrap_or_else(|| chrono::Utc::now().timestamp_millis());
        if a.messages.get(&ch_id).is_some_and(|e| e.msgs.iter().any(|m| m.id.0 == sf_id)) {
            continue;
        }
        let mut msg = crate::model::Message::default();
        msg.id = crate::model::Id(sf_id);
        msg.channel = ch_id;
        msg.timestamp = ts_ms / 1000;
        if kind_str == "call" {
            let caller_id = item.get("callerId").and_then(|v| v.as_str()).and_then(|s| s.parse::<u64>().ok()).unwrap_or(a.me.id.0);
            let other_id = item.get("otherId").and_then(|v| v.as_str()).and_then(|s| s.parse::<u64>().ok()).unwrap_or(caller_id);
            let missed = item.get("missed").and_then(|v| v.as_bool()).unwrap_or(false);
            let dur_sec = item.get("durationSec").and_then(|v| v.as_i64()).unwrap_or(0);
            msg.author = crate::model::Id(caller_id);
            msg.kind = crate::model::MessageKind::Call;
            msg.type_id = 3;
            msg.call = Some(crate::model::CallInfo {
                participants: if missed { vec![crate::model::Id(caller_id)] } else { vec![crate::model::Id(caller_id), crate::model::Id(other_id)] },
                duration_ms: if missed { None } else { Some(dur_sec * 1000) },
            });
        } else {
            let author_id = item.get("authorId").and_then(|v| v.as_str()).and_then(|s| s.parse::<u64>().ok()).unwrap_or(a.me.id.0);
            let content = item.get("content").and_then(|v| v.as_str()).unwrap_or("").to_string();
            msg.author = crate::model::Id(author_id);
            msg.content = gpui::SharedString::from(content);
            msg.kind = crate::model::MessageKind::Default;
            msg.type_id = 0;
        }
        fake_dm_insert_message(a, ch_id, msg);
        count += 1;
    }
    count
}

fn fake_dm_channel_members(app: &PhoenixApp, ch_id: crate::model::Id) -> Vec<(u64, String)> {
    let me_lbl = if !app.me.display_name.is_empty() { app.me.display_name.to_string() } else { app.me.name.to_string() };
    let mut out = vec![(app.me.id.0, me_lbl)];
    let mut seen = std::collections::HashSet::new();
    seen.insert(app.me.id.0);
    if let Some(entry) = app.messages.get(&ch_id) {
        for m in entry.msgs.iter().rev() {
            if seen.insert(m.author.0) {
                let name = app.users.get(&m.author).map(|u| if !u.display_name.is_empty() { u.display_name.to_string() } else { u.name.to_string() }).unwrap_or_else(|| format!("User {}", m.author.0));
                out.push((m.author.0, name));
                if out.len() >= 12 {
                    break;
                }
            }
        }
    }
    if out.len() == 1 {
        if let Some(ch) = app.channels.get(&ch_id) {
            let ch_name = ch.name.to_string();
            if let Some(u) = app.users.values().find(|u| u.id != app.me.id && (u.name.eq_ignore_ascii_case(&ch_name) || ch_name.contains(&u.name.to_string()))) {
                out.push((u.id.0, u.name.to_string()));
            }
        }
    }
    out
}

fn render_fake_dm(app: &PhoenixApp, cx: &mut Context<PhoenixApp>) -> AnyElement {
    let sel_ch = app.sel.channel;
    let is_dm = sel_ch.is_some_and(|cid| app.dms.contains(&cid) || app.channels.get(&cid).is_some_and(|c| c.guild.is_none()));
    let members = sel_ch.map(|cid| fake_dm_channel_members(app, cid)).unwrap_or_default();
    let is_group = members.len() > 2;
    let me_id = app.me.id.0;
    let other_id = members.iter().find(|(id, _)| *id != me_id).map(|(id, _)| *id).unwrap_or(me_id);

    let st = {
        let mut s = fake_dm_state().lock().unwrap();
        if s.sender_id == 0 || !members.iter().any(|(id, _)| *id == s.sender_id) {
            s.sender_id = me_id;
        }
        if s.caller_id == 0 || !members.iter().any(|(id, _)| *id == s.caller_id) {
            s.caller_id = me_id;
        }
        if s.receiver_id == 0 || !members.iter().any(|(id, _)| *id == s.receiver_id) {
            s.receiver_id = other_id;
        }
        s.clone()
    };

    let ch_saved_count = sel_ch.map(|cid| {
        let cs = cid.0.to_string();
        fake_dm_load_persisted().iter().filter(|v| v.get("channelId").and_then(|x| x.as_str()) == Some(cs.as_str())).count()
    }).unwrap_or(0);

    let title = match (st.mode, is_group) {
        (0, true) => "Fake DM (Group)",
        (0, false) => "Fake DM",
        (_, true) => "Fake Call (Group)",
        (_, false) => "Fake Call",
    };
    let e_cl = cx.entity();
    let mut body = div().flex().flex_col().gap(z(8.));

    // Mode tabs (Message | Call)
    let e_tm = cx.entity();
    let e_tc = cx.entity();
    body = body.child(
        div()
            .flex()
            .gap(z(6.))
            .child(
                div()
                    .id("fdm-tab-msg")
                    .flex_1()
                    .py(z(5.))
                    .rounded(z(6.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .bg(if st.mode == 0 { gpui::rgb(0x5865f2) } else { gpui::rgba(0xffffff12) })
                    .text_size(z(11.))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(if st.mode == 0 { gpui::rgb(0xffffff) } else { gpui::rgba(0xffffff99) })
                    .child("💬 Message")
                    .on_click(move |_, _, cx| {
                        fake_dm_state().lock().unwrap().mode = 0;
                        e_tm.update(cx, |_, cx| cx.notify());
                    }),
            )
            .child(
                div()
                    .id("fdm-tab-call")
                    .flex_1()
                    .py(z(5.))
                    .rounded(z(6.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .bg(if st.mode == 1 { gpui::rgb(0x5865f2) } else { gpui::rgba(0xffffff12) })
                    .text_size(z(11.))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(if st.mode == 1 { gpui::rgb(0xffffff) } else { gpui::rgba(0xffffff99) })
                    .child("📞 Call")
                    .on_click(move |_, _, cx| {
                        fake_dm_state().lock().unwrap().mode = 1;
                        e_tc.update(cx, |_, cx| cx.notify());
                    }),
            ),
    );

    if !is_dm || sel_ch.is_none() {
        body = body.child(
            div()
                .py(z(16.))
                .px(z(12.))
                .rounded(z(8.))
                .bg(gpui::rgba(0xffffff08))
                .text_size(z(12.))
                .text_color(gpui::rgba(0xffffff73))
                .child("Open a DM or group DM to use FakeDM."),
        );
        return shell_card("dcp-fakedm", title, Some("DM only".to_string()), 430., e_cl, body);
    }

    let ch_id = sel_ch.unwrap();

    // Helper for sender / caller buttons with real avatars
    let sender_btn = |bid: &'static str, uid: u64, name: String, active: bool, user_opt: Option<&crate::model::User>| {
        let e_s = cx.entity();
        div()
            .id(bid)
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(z(7.))
            .px(z(9.))
            .py(z(6.))
            .rounded(z(8.))
            .cursor_pointer()
            .bg(if active { gpui::rgba(0x5865f226) } else { gpui::rgba(0xffffff08) })
            .border_1()
            .border_color(if active { gpui::rgb(0x5865f2) } else { gpui::rgba(0xffffff10) })
            .hover(|s| s.bg(gpui::rgba(0x5865f238)))
            .child(crate::ui::avatar(user_opt, 24.))
            .child(
                div()
                    .min_w_0()
                    .text_size(z(12.))
                    .font_weight(if active { gpui::FontWeight::SEMIBOLD } else { gpui::FontWeight::NORMAL })
                    .text_color(if active { gpui::rgb(0xffffff) } else { gpui::rgba(0xffffffaa) })
                    .text_ellipsis()
                    .overflow_hidden()
                    .child(name),
            )
            .on_click(move |_, _, cx| {
                let mut s = fake_dm_state().lock().unwrap();
                if s.mode == 0 {
                    s.sender_id = uid;
                } else if bid == "fdm-c-me" {
                    s.caller_id = uid;
                    s.receiver_id = other_id;
                } else {
                    s.caller_id = uid;
                    s.receiver_id = me_id;
                }
                e_s.update(cx, |_, cx| cx.notify());
            })
    };

    if st.mode == 0 {
        // Message mode: Sender row
        let me_name = app.me.name.to_string();
        let other_user = app.users.get(&crate::model::Id(other_id));
        let other_name = members.iter().find(|(id, _)| *id == other_id).map(|(_, n)| n.clone()).unwrap_or_else(|| "Other".to_string());
        if !is_group {
            body = body.child(
                div()
                    .flex()
                    .gap(z(6.))
                    .child(sender_btn("fdm-s-me", me_id, me_name, st.sender_id == me_id, Some(&app.me)))
                    .child(sender_btn("fdm-s-other", other_id, other_name, st.sender_id != me_id, other_user)),
            );
        } else {
            let cur_name = members.iter().find(|(id, _)| *id == st.sender_id).map(|(_, n)| n.clone()).unwrap_or_else(|| me_name.clone());
            let m_list = members.clone();
            let e_cyc = cx.entity();
            body = body.child(
                div()
                    .flex()
                    .items_center()
                    .gap(z(6.))
                    .child(div().text_size(z(11.)).text_color(gpui::rgba(0xffffff73)).child("From:"))
                    .child(
                        div()
                            .id("fdm-group-sender")
                            .flex_1()
                            .px(z(8.))
                            .py(z(5.))
                            .rounded(z(6.))
                            .cursor_pointer()
                            .bg(gpui::rgba(0xffffff12))
                            .border_1()
                            .border_color(gpui::rgba(0xffffff20))
                            .text_size(z(12.))
                            .text_color(gpui::rgb(0xffffff))
                            .child(format!("{cur_name} (click to cycle)"))
                            .on_click(move |_, _, cx| {
                                let mut s = fake_dm_state().lock().unwrap();
                                if let Some(idx) = m_list.iter().position(|(id, _)| *id == s.sender_id) {
                                    s.sender_id = m_list[(idx + 1) % m_list.len()].0;
                                } else if let Some((id, _)) = m_list.first() {
                                    s.sender_id = *id;
                                }
                                e_cyc.update(cx, |_, cx| cx.notify());
                            }),
                    ),
            );
        }
    } else {
        // Call mode: Caller / Receiver selector
        let me_name = app.me.name.to_string();
        let other_user = app.users.get(&crate::model::Id(other_id));
        let other_name = members.iter().find(|(id, _)| *id == other_id).map(|(_, n)| n.clone()).unwrap_or_else(|| "Other".to_string());
        if !is_group {
            body = body.child(
                div()
                    .flex()
                    .gap(z(6.))
                    .child(sender_btn("fdm-c-me", me_id, me_name, st.caller_id == me_id, Some(&app.me)))
                    .child(sender_btn("fdm-c-other", other_id, other_name, st.caller_id != me_id, other_user)),
            );
        } else {
            let cname = members.iter().find(|(id, _)| *id == st.caller_id).map(|(_, n)| n.clone()).unwrap_or_else(|| me_name.clone());
            let rname = members.iter().find(|(id, _)| *id == st.receiver_id).map(|(_, n)| n.clone()).unwrap_or_else(|| other_name.clone());
            let m1 = members.clone();
            let m2 = members.clone();
            let e_c1 = cx.entity();
            let e_c2 = cx.entity();
            body = body.child(
                div()
                    .flex()
                    .gap(z(6.))
                    .child(
                        div()
                            .id("fdm-grp-caller")
                            .flex_1()
                            .px(z(8.))
                            .py(z(5.))
                            .rounded(z(6.))
                            .cursor_pointer()
                            .bg(gpui::rgba(0xffffff12))
                            .text_size(z(11.))
                            .text_color(gpui::rgb(0xffffff))
                            .child(format!("Caller: {cname}"))
                            .on_click(move |_, _, cx| {
                                let mut s = fake_dm_state().lock().unwrap();
                                if let Some(idx) = m1.iter().position(|(id, _)| *id == s.caller_id) {
                                    s.caller_id = m1[(idx + 1) % m1.len()].0;
                                }
                                e_c1.update(cx, |_, cx| cx.notify());
                            }),
                    )
                    .child(
                        div()
                            .id("fdm-grp-recvr")
                            .flex_1()
                            .px(z(8.))
                            .py(z(5.))
                            .rounded(z(6.))
                            .cursor_pointer()
                            .bg(gpui::rgba(0xffffff12))
                            .text_size(z(11.))
                            .text_color(gpui::rgb(0xffffff))
                            .child(format!("Recvr: {rname}"))
                            .on_click(move |_, _, cx| {
                                let mut s = fake_dm_state().lock().unwrap();
                                if let Some(idx) = m2.iter().position(|(id, _)| *id == s.receiver_id) {
                                    s.receiver_id = m2[(idx + 1) % m2.len()].0;
                                }
                                e_c2.update(cx, |_, cx| cx.notify());
                            }),
                    ),
            );
        }

        // Answered / Missed toggle + Duration (min)
        let e_ans = cx.entity();
        let e_mis = cx.entity();
        let cur_dur = st.call_duration_min;
        body = body.child(
            div()
                .flex()
                .items_center()
                .gap(z(6.))
                .child(
                    div()
                        .id("fdm-call-ans")
                        .flex_1()
                        .py(z(4.))
                        .rounded(z(6.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .bg(if !st.call_missed { gpui::rgb(0x3ba55c) } else { gpui::rgba(0xffffff12) })
                        .text_size(z(11.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(if !st.call_missed { gpui::rgb(0xffffff) } else { gpui::rgba(0xffffff73) })
                        .child("✅ Answered")
                        .on_click(move |_, _, cx| {
                            fake_dm_state().lock().unwrap().call_missed = false;
                            e_ans.update(cx, |_, cx| cx.notify());
                        }),
                )
                .child(
                    div()
                        .id("fdm-call-miss")
                        .flex_1()
                        .py(z(4.))
                        .rounded(z(6.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .bg(if st.call_missed { gpui::rgb(0xed4245) } else { gpui::rgba(0xffffff12) })
                        .text_size(z(11.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(if st.call_missed { gpui::rgb(0xffffff) } else { gpui::rgba(0xffffff73) })
                        .child("❌ Missed")
                        .on_click(move |_, _, cx| {
                            fake_dm_state().lock().unwrap().call_missed = true;
                            e_mis.update(cx, |_, cx| cx.notify());
                        }),
                )
                .when(!st.call_missed, |d| {
                    d.child(
                        div()
                            .id("fdm-call-dur")
                            .px(z(8.))
                            .py(z(4.))
                            .rounded(z(6.))
                            .cursor_pointer()
                            .bg(gpui::rgba(0x0000004d))
                            .border_1()
                            .border_color(gpui::rgba(0xffffff18))
                            .text_size(z(11.))
                            .text_color(gpui::rgb(0xffffff))
                            .child(format!("{cur_dur} min"))
                            .on_click({
                                let e_of = cx.entity();
                                move |_, _, cx| {
                                    let init = cur_dur.to_string();
                                    e_of.update(cx, |a, cx| {
                                        open_form(
                                            a,
                                            "Call Duration (minutes)",
                                            vec![crate::ui::modals::Field::new("Minutes".into(), "5".into(), init)],
                                            "Save",
                                            move |a, vals, cx| {
                                                if let Some(m) = vals.first().and_then(|v| v.trim().parse::<u32>().ok()) {
                                                    fake_dm_state().lock().unwrap().call_duration_min = m.max(1);
                                                }
                                                a.parity_toast("Updated call duration.", cx);
                                                cx.notify();
                                            },
                                            cx,
                                        );
                                    });
                                }
                            }),
                    )
                }),
        );
    }

    // Date row (Date : [YYYY-MM-DD HH:MM] [Now])
    let cur_date = st.date_str.clone();
    let e_now = cx.entity();
    body = body.child(
        div()
            .flex()
            .items_center()
            .gap(z(7.))
            .child(div().text_size(z(11.)).text_color(gpui::rgba(0xffffff66)).child("Date :"))
            .child(
                div()
                    .id("fdm-date-edit")
                    .flex_1()
                    .px(z(8.))
                    .py(z(4.))
                    .rounded(z(6.))
                    .cursor_pointer()
                    .bg(gpui::rgba(0x0000004d))
                    .border_1()
                    .border_color(gpui::rgba(0xffffff18))
                    .text_size(z(12.))
                    .text_color(gpui::rgb(0xffffff))
                    .child(cur_date.clone())
                    .on_click({
                        let e_of = cx.entity();
                        move |_, _, cx| {
                            let init = cur_date.clone();
                            e_of.update(cx, |a, cx| {
                                open_form(
                                    a,
                                    "Set Fake Timestamp",
                                    vec![crate::ui::modals::Field::new("YYYY-MM-DD HH:MM".into(), "2026-12-22 10:00".into(), init)],
                                    "Set Date",
                                    move |a, vals, cx| {
                                        let raw = vals.first().map(|s| s.trim().to_string()).unwrap_or_default();
                                        if fake_dm_parse_ms(&raw).is_some() {
                                            fake_dm_state().lock().unwrap().date_str = raw.replace('T', " ");
                                            fake_dm_state().lock().unwrap().status = Some(("Date updated".to_string(), true));
                                        } else {
                                            fake_dm_state().lock().unwrap().status = Some(("Invalid Date!".to_string(), false));
                                        }
                                        a.parity_toast("FakeDM timestamp checked.", cx);
                                        cx.notify();
                                    },
                                    cx,
                                );
                            });
                        }
                    }),
            )
            .child(
                div()
                    .id("fdm-date-now")
                    .px(z(9.))
                    .py(z(4.))
                    .rounded(z(5.))
                    .cursor_pointer()
                    .bg(gpui::rgba(0xffffff12))
                    .hover(|s| s.bg(gpui::rgba(0xffffff22)))
                    .text_size(z(11.))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(gpui::rgba(0xffffffaa))
                    .child("Now")
                    .on_click(move |_, _, cx| {
                        fake_dm_state().lock().unwrap().date_str = fake_dm_now_str();
                        e_now.update(cx, |_, cx| cx.notify());
                    }),
            ),
    );

    if st.mode == 0 {
        // Message input box + Send / Clear buttons
        let cur_draft = st.draft_text.clone();
        let e_send = cx.entity();
        let e_clr = cx.entity();
        let e_res = cx.entity();
        body = body.child(
            div()
                .flex()
                .items_end()
                .gap(z(8.))
                .child(
                    div()
                        .id("fdm-msg-input")
                        .flex_1()
                        .min_h(z(44.))
                        .px(z(10.))
                        .py(z(8.))
                        .rounded(z(8.))
                        .cursor_pointer()
                        .bg(gpui::rgba(0x00000038))
                        .border_1()
                        .border_color(gpui::rgba(0xffffff14))
                        .hover(|s| s.border_color(gpui::rgb(0x5865f2)))
                        .text_size(z(13.))
                        .text_color(if cur_draft.is_empty() { gpui::rgba(0xffffff48) } else { gpui::rgb(0xffffff) })
                        .child(if cur_draft.is_empty() { "Click to type message…".to_string() } else { cur_draft.clone() })
                        .on_click({
                            let e_of = cx.entity();
                            move |_, _, cx| {
                                let init = cur_draft.clone();
                                e_of.update(cx, |a, cx| {
                                    open_form(
                                        a,
                                        "Fake DM Message",
                                        vec![crate::ui::modals::Field::new("Message text".into(), "Type message to inject…".into(), init)],
                                        "Inject",
                                        move |a, vals, cx| {
                                            let text = vals.first().map(|s| s.trim().to_string()).unwrap_or_default();
                                            if text.is_empty() {
                                                return;
                                            }
                                            let (author_id, date_str, offset) = {
                                                let mut s = fake_dm_state().lock().unwrap();
                                                s.id_counter += 1;
                                                (s.sender_id, s.date_str.clone(), s.id_counter)
                                            };
                                            let Some(base_ms) = fake_dm_parse_ms(&date_str) else {
                                                fake_dm_state().lock().unwrap().status = Some(("Invalid Date!".to_string(), false));
                                                cx.notify();
                                                return;
                                            };
                                            let actual_ms = base_ms + fake_dm_random_sec_offset() * 1000;
                                            let sf = fake_dm_unique_snowflake(actual_ms, offset);
                                            let mut msg = crate::model::Message::default();
                                            msg.id = crate::model::Id(sf);
                                            msg.channel = ch_id;
                                            msg.author = crate::model::Id(author_id);
                                            msg.timestamp = actual_ms / 1000;
                                            msg.content = gpui::SharedString::from(text.clone());
                                            msg.kind = crate::model::MessageKind::Default;
                                            msg.type_id = 0;
                                            fake_dm_insert_message(a, ch_id, msg);

                                            let iso = chrono::DateTime::from_timestamp_millis(actual_ms)
                                                .map(|d| d.to_rfc3339())
                                                .unwrap_or_default();
                                            let mut all = fake_dm_load_persisted();
                                            all.push(serde_json::json!({
                                                "type": "message",
                                                "channelId": ch_id.0.to_string(),
                                                "authorId": author_id.to_string(),
                                                "content": text,
                                                "timestamp": iso,
                                                "snowflakeId": sf.to_string(),
                                            }));
                                            fake_dm_save_persisted(&all);

                                            {
                                                let mut s = fake_dm_state().lock().unwrap();
                                                s.draft_text.clear();
                                                s.date_str = fake_dm_advance_minute(&date_str);
                                                s.status = Some(("Message injected ✓".to_string(), true));
                                            }
                                            cx.notify();
                                        },
                                        cx,
                                    );
                                });
                            }
                        }),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(z(5.))
                        .child(
                            div()
                                .id("fdm-send-btn")
                                .px(z(14.))
                                .py(z(6.))
                                .rounded(z(7.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .bg(gpui::rgb(0x5865f2))
                                .hover(|s| s.opacity(0.88))
                                .text_size(z(12.))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(gpui::rgb(0xffffff))
                                .child("Send")
                                .on_click(move |_, _, cx| {
                                    let draft = fake_dm_state().lock().unwrap().draft_text.clone();
                                    if draft.trim().is_empty() {
                                        e_send.update(cx, |a, cx| {
                                            open_form(
                                                a,
                                                "Fake DM Message",
                                                vec![crate::ui::modals::Field::new("Message text".into(), "Type message to inject…".into(), "")],
                                                "Send",
                                                move |a, vals, cx| {
                                                    let text = vals.first().map(|s| s.trim().to_string()).unwrap_or_default();
                                                    if text.is_empty() { return; }
                                                    let (author_id, date_str, offset) = {
                                                        let mut s = fake_dm_state().lock().unwrap();
                                                        s.id_counter += 1;
                                                        (s.sender_id, s.date_str.clone(), s.id_counter)
                                                    };
                                                    let Some(base_ms) = fake_dm_parse_ms(&date_str) else {
                                                        fake_dm_state().lock().unwrap().status = Some(("Invalid Date!".to_string(), false));
                                                        cx.notify();
                                                        return;
                                                    };
                                                    let actual_ms = base_ms + fake_dm_random_sec_offset() * 1000;
                                                    let sf = fake_dm_unique_snowflake(actual_ms, offset);
                                                    let mut msg = crate::model::Message::default();
                                                    msg.id = crate::model::Id(sf);
                                                    msg.channel = ch_id;
                                                    msg.author = crate::model::Id(author_id);
                                                    msg.timestamp = actual_ms / 1000;
                                                    msg.content = gpui::SharedString::from(text.clone());
                                                    fake_dm_insert_message(a, ch_id, msg);
                                                    let iso = chrono::DateTime::from_timestamp_millis(actual_ms).map(|d| d.to_rfc3339()).unwrap_or_default();
                                                    let mut all = fake_dm_load_persisted();
                                                    all.push(serde_json::json!({
                                                        "type": "message",
                                                        "channelId": ch_id.0.to_string(),
                                                        "authorId": author_id.to_string(),
                                                        "content": text,
                                                        "timestamp": iso,
                                                        "snowflakeId": sf.to_string(),
                                                    }));
                                                    fake_dm_save_persisted(&all);
                                                    let mut s = fake_dm_state().lock().unwrap();
                                                    s.draft_text.clear();
                                                    s.date_str = fake_dm_advance_minute(&date_str);
                                                    s.status = Some(("Message injected ✓".to_string(), true));
                                                    cx.notify();
                                                },
                                                cx,
                                            );
                                        });
                                        return;
                                    }
                                    e_send.update(cx, |a, cx| {
                                        let (author_id, date_str, offset) = {
                                            let mut s = fake_dm_state().lock().unwrap();
                                            s.id_counter += 1;
                                            (s.sender_id, s.date_str.clone(), s.id_counter)
                                        };
                                        if let Some(base_ms) = fake_dm_parse_ms(&date_str) {
                                            let actual_ms = base_ms + fake_dm_random_sec_offset() * 1000;
                                            let sf = fake_dm_unique_snowflake(actual_ms, offset);
                                            let mut msg = crate::model::Message::default();
                                            msg.id = crate::model::Id(sf);
                                            msg.channel = ch_id;
                                            msg.author = crate::model::Id(author_id);
                                            msg.timestamp = actual_ms / 1000;
                                            msg.content = gpui::SharedString::from(draft.trim().to_string());
                                            fake_dm_insert_message(a, ch_id, msg);
                                            let iso = chrono::DateTime::from_timestamp_millis(actual_ms).map(|d| d.to_rfc3339()).unwrap_or_default();
                                            let mut all = fake_dm_load_persisted();
                                            all.push(serde_json::json!({
                                                "type": "message",
                                                "channelId": ch_id.0.to_string(),
                                                "authorId": author_id.to_string(),
                                                "content": draft.trim(),
                                                "timestamp": iso,
                                                "snowflakeId": sf.to_string(),
                                            }));
                                            fake_dm_save_persisted(&all);
                                            let mut s = fake_dm_state().lock().unwrap();
                                            s.draft_text.clear();
                                            s.date_str = fake_dm_advance_minute(&date_str);
                                            s.status = Some(("Message injected ✓".to_string(), true));
                                        }
                                        cx.notify();
                                    });
                                }),
                        )
                        .child(
                            div()
                                .id("fdm-clear-btn")
                                .px(z(10.))
                                .py(z(5.))
                                .rounded(z(7.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .bg(gpui::rgba(0xed42451a))
                                .hover(|s| s.bg(gpui::rgba(0xed424538)))
                                .text_size(z(11.))
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(gpui::rgb(0xed4245))
                                .child("Clear")
                                .on_click(move |_, _, cx| {
                                    e_clr.update(cx, |a, cx| {
                                        let n = fake_dm_clear_channel(a, ch_id);
                                        fake_dm_state().lock().unwrap().status = Some((format!("{n} msgs deleted ✓"), true));
                                        cx.notify();
                                    });
                                }),
                        ),
                ),
        );
        if ch_saved_count > 0 {
            body = body.child(
                div()
                    .id("fdm-restore-btn")
                    .py(z(4.))
                    .px(z(10.))
                    .rounded(z(6.))
                    .cursor_pointer()
                    .bg(gpui::rgba(0xffffff0e))
                    .hover(|s| s.bg(gpui::rgba(0xffffff1c)))
                    .text_size(z(11.))
                    .text_color(gpui::rgba(0xffffffcc))
                    .child(format!("Restore {ch_saved_count} saved fake(s) into chat"))
                    .on_click(move |_, _, cx| {
                        e_res.update(cx, |a, cx| {
                            let n = fake_dm_restore_channel(a, ch_id);
                            fake_dm_state().lock().unwrap().status = Some((format!("Restored {n} item(s) ✓"), true));
                            cx.notify();
                        });
                    }),
            );
        }
    } else {
        // Call mode: Inject Call + Clear
        let e_inj = cx.entity();
        let e_clr = cx.entity();
        body = body.child(
            div()
                .flex()
                .gap(z(6.))
                .child(
                    div()
                        .id("fdm-inject-call")
                        .flex_1()
                        .py(z(7.))
                        .rounded(z(7.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x5865f2))
                        .hover(|s| s.opacity(0.88))
                        .text_size(z(12.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(gpui::rgb(0xffffff))
                        .child("Inject Call")
                        .on_click(move |_, _, cx| {
                            e_inj.update(cx, |a, cx| {
                                let (caller_id, recvr_id, missed, dur_min, date_str, offset) = {
                                    let mut s = fake_dm_state().lock().unwrap();
                                    s.id_counter += 1;
                                    (s.caller_id, s.receiver_id, s.call_missed, s.call_duration_min, s.date_str.clone(), s.id_counter)
                                };
                                let Some(base_ms) = fake_dm_parse_ms(&date_str) else {
                                    fake_dm_state().lock().unwrap().status = Some(("Invalid Date!".to_string(), false));
                                    cx.notify();
                                    return;
                                };
                                let actual_ms = base_ms + fake_dm_random_sec_offset() * 1000;
                                let dur_sec = if missed { 0 } else { (dur_min as i64) * 60 };
                                let sf = fake_dm_unique_snowflake(actual_ms, offset);
                                let mut msg = crate::model::Message::default();
                                msg.id = crate::model::Id(sf);
                                msg.channel = ch_id;
                                msg.author = crate::model::Id(caller_id);
                                msg.timestamp = actual_ms / 1000;
                                msg.kind = crate::model::MessageKind::Call;
                                msg.type_id = 3;
                                msg.call = Some(crate::model::CallInfo {
                                    participants: if missed {
                                        vec![crate::model::Id(caller_id)]
                                    } else {
                                        vec![crate::model::Id(caller_id), crate::model::Id(recvr_id)]
                                    },
                                    duration_ms: if missed { None } else { Some(dur_sec * 1000) },
                                });
                                fake_dm_insert_message(a, ch_id, msg);

                                let iso = chrono::DateTime::from_timestamp_millis(actual_ms).map(|d| d.to_rfc3339()).unwrap_or_default();
                                let end_iso = chrono::DateTime::from_timestamp_millis(actual_ms + dur_sec * 1000)
                                    .map(|d| d.to_rfc3339())
                                    .unwrap_or_default();
                                let mut all = fake_dm_load_persisted();
                                all.push(serde_json::json!({
                                    "type": "call",
                                    "channelId": ch_id.0.to_string(),
                                    "callerId": caller_id.to_string(),
                                    "otherId": recvr_id.to_string(),
                                    "missed": missed,
                                    "durationSec": dur_sec,
                                    "timestamp": iso,
                                    "endedTimestamp": end_iso,
                                    "snowflakeId": sf.to_string(),
                                }));
                                fake_dm_save_persisted(&all);

                                let mut s = fake_dm_state().lock().unwrap();
                                s.date_str = fake_dm_advance_minute(&date_str);
                                s.status = Some((if missed { "Missed call injected ✓" } else { "Call injected ✓" }.to_string(), true));
                                cx.notify();
                            });
                        }),
                )
                .child(
                    div()
                        .id("fdm-call-clear")
                        .px(z(12.))
                        .py(z(7.))
                        .rounded(z(7.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .bg(gpui::rgba(0xed42451a))
                        .hover(|s| s.bg(gpui::rgba(0xed424538)))
                        .text_size(z(11.))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(gpui::rgb(0xed4245))
                        .child("Clear")
                        .on_click(move |_, _, cx| {
                            e_clr.update(cx, |a, cx| {
                                let n = fake_dm_clear_channel(a, ch_id);
                                fake_dm_state().lock().unwrap().status = Some((format!("{n} msgs deleted ✓"), true));
                                cx.notify();
                            });
                        }),
                ),
        );
    }

    // Status bar
    let (status_txt, status_ok) = st.status.clone().unwrap_or_else(|| (format!("{ch_saved_count} saved in this DM"), true));
    body = body.child(
        div()
            .flex()
            .justify_center()
            .pt(z(2.))
            .text_size(z(11.))
            .text_color(if st.status.is_none() { gpui::rgba(0xffffff59) } else if status_ok { gpui::rgb(0x3ba55c) } else { gpui::rgb(0xed4245) })
            .child(status_txt),
    );

    shell_card("dcp-fakedm", title, Some(format!("{ch_saved_count} saved")), 430., e_cl, body)
}

fn render_custom_profile(app: &PhoenixApp, cx: &mut Context<PhoenixApp>) -> AnyElement {
    let (dn, pronouns, bio, banner, accent) = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        (
            c.get_str("customProfile", "displayName", ""),
            c.get_str("customProfile", "pronouns", ""),
            c.get_str("customProfile", "bio", ""),
            c.get_str("customProfile", "bannerUrl", ""),
            c.get_str("customProfile", "accentHex", "#7c3aed"),
        )
    };
    let parsed_acc = u32::from_str_radix(accent.trim().trim_start_matches('#'), 16).unwrap_or(0x7c3aed);
    let e_cl = cx.entity();
    let e_edit = cx.entity();
    let e_rst = cx.entity();
    let e_cp = cx.entity();
    let (dn0, pr0, bi0, ba0, ac0) = (dn.clone(), pronouns.clone(), bio.clone(), banner.clone(), accent.clone());
    let json_snap = serde_json::json!({
        "displayName": dn,
        "pronouns": pronouns,
        "bio": bio,
        "bannerUrl": banner,
        "accentHex": accent,
    })
    .to_string();

    let body = div()
        .flex()
        .flex_col()
        .gap(z(8.))
        .child(
            div()
                .p(z(10.))
                .rounded(z(10.))
                .bg(gpui::rgba(0xffffff0f))
                .border_1()
                .border_color(gpui::rgba((parsed_acc << 8) | 0x66))
                .flex()
                .flex_col()
                .gap(z(6.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(z(8.))
                        .child(crate::ui::avatar(Some(&app.me), 34.))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_size(z(12.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(gpui::rgb(parsed_acc))
                                        .text_ellipsis()
                                        .child(if dn.is_empty() { app.me.display_name.to_string() } else { dn }),
                                )
                                .child(
                                    div()
                                        .text_size(z(9.5))
                                        .text_color(gpui::rgb(0x9e97b0))
                                        .text_ellipsis()
                                        .child(if pronouns.is_empty() {
                                            format!("@{}", app.me.name)
                                        } else {
                                            format!("@{} · {pronouns}", app.me.name)
                                        }),
                                ),
                        ),
                )
                .child(
                    div()
                        .text_size(z(10.5))
                        .text_color(gpui::rgb(0xd8d4e6))
                        .child(if bio.is_empty() { "No local bio override set.".to_string() } else { bio }),
                )
                .when(!banner.is_empty(), |d| {
                    d.child(
                        div()
                            .text_size(z(9.5))
                            .text_color(gpui::rgb(0x9e97b0))
                            .text_ellipsis()
                            .child(format!("Banner: {banner}")),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .justify_end()
                .gap(z(6.))
                .child(
                    pill_btn("dcp-cp-edit", "Edit Profile", gpui::rgb(0x7c3aed), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                        let (d1, p1, b1, ba1, a1) = (dn0.clone(), pr0.clone(), bi0.clone(), ba0.clone(), ac0.clone());
                        e_edit.update(cx, |a, cx| {
                            open_form(
                                a,
                                "Edit Custom Profile (Local)",
                                vec![
                                    crate::ui::modals::Field::new("Display Name".into(), "Local display name".into(), d1),
                                    crate::ui::modals::Field::new("Pronouns".into(), "they/them, he/him...".into(), p1),
                                    crate::ui::modals::Field::new("Bio".into(), "Local bio override...".into(), b1).rows(3),
                                    crate::ui::modals::Field::new("Banner URL".into(), "https://...".into(), ba1),
                                    crate::ui::modals::Field::new("Accent Hex".into(), "#7c3aed".into(), a1),
                                ],
                                "Save Profile",
                                move |a, vals, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    h.config_mut().set_value("customProfile", "displayName", serde_json::json!(vals.first().cloned().unwrap_or_default()));
                                    h.config_mut().set_value("customProfile", "pronouns", serde_json::json!(vals.get(1).cloned().unwrap_or_default()));
                                    h.config_mut().set_value("customProfile", "bio", serde_json::json!(vals.get(2).cloned().unwrap_or_default()));
                                    h.config_mut().set_value("customProfile", "bannerUrl", serde_json::json!(vals.get(3).cloned().unwrap_or_default()));
                                    h.config_mut().set_value("customProfile", "accentHex", serde_json::json!(vals.get(4).cloned().unwrap_or_else(|| "#7c3aed".into())));
                                    h.set_enabled("customProfile", true);
                                    let _ = h.save_config();
                                    drop(h);
                                    a.parity_toast("Saved custom profile override.", cx);
                                    cx.notify();
                                },
                                cx,
                            );
                        });
                    }),
                )
                .child(
                    pill_btn("dcp-cp-cp", "Copy JSON", gpui::rgba(0xffffff16), gpui::rgb(0xf5f2ff)).on_click(move |_, _, cx| {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(json_snap.clone()));
                        e_cp.update(cx, |a, cx| a.parity_toast("Copied Custom Profile JSON.", cx));
                    }),
                )
                .child(
                    pill_btn("dcp-cp-rst", "Reset", gpui::rgb(0xda373c), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        for k in ["displayName", "pronouns", "bio", "bannerUrl"] {
                            h.config_mut().set_value("customProfile", k, serde_json::json!(""));
                        }
                        h.config_mut().set_value("customProfile", "accentHex", serde_json::json!("#7c3aed"));
                        let _ = h.save_config();
                        drop(h);
                        e_rst.update(cx, |a, cx| {
                            a.parity_toast("Cleared custom profile override.", cx);
                            cx.notify();
                        });
                    }),
                ),
        );
    shell_card("dcp-cp", "Custom Profile", Some("LOCAL".into()), 360., e_cl, body)
}

fn pse_build_url(engine: &str, query: &str) -> String {
    let encoded: String = query
        .bytes()
        .flat_map(|b| {
            if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
                vec![b as char]
            } else if b == b' ' {
                vec!['+']
            } else {
                format!("%{b:02X}").chars().collect()
            }
        })
        .collect();
    match engine {
        "Brave" => format!("https://search.brave.com/search?q={encoded}"),
        "Startpage" => format!("https://www.startpage.com/do/search?query={encoded}"),
        "SearXNG" => format!("https://searx.be/search?q={encoded}"),
        _ => format!("https://duckduckgo.com/?q={encoded}"),
    }
}

fn pse_open_url(url: &str) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .creation_flags(0x0800_0000)
            .spawn();
    }
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
}

fn render_private_search(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let (engine, history) = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        (
            c.get_str("privateSearchEngine.desktop", "engine", "DuckDuckGo"),
            c.get_string_list("privateSearchEngine.desktop", "history"),
        )
    };
    let e_cl = cx.entity();
    let e_q = cx.entity();
    let e_clr = cx.entity();
    let eng_for_q = engine.clone();

    let mut hist_box = div().id("dcp-pse-hist").flex().flex_col().gap(z(4.)).max_h(z(130.)).overflow_y_scroll();
    for (hi, item) in history.iter().rev().take(8).enumerate() {
        let url_open = pse_build_url(&engine, item);
        let e_open = cx.entity();
        hist_box = hist_box.child(
            div()
                .id(format!("dcp-pse-h-{hi}"))
                .px(z(8.))
                .py(z(4.))
                .rounded(z(6.))
                .bg(gpui::rgba(0xffffff0c))
                .flex()
                .items_center()
                .justify_between()
                .cursor_pointer()
                .on_click(move |_, _, cx| {
                    pse_open_url(&url_open);
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(url_open.clone()));
                    e_open.update(cx, |a, cx| a.parity_toast("Opened & copied search URL.", cx));
                })
                .child(div().text_size(z(10.)).text_color(gpui::rgb(0xe9e4f5)).text_ellipsis().child(item.clone()))
                .child(div().text_size(z(9.)).text_color(gpui::rgb(0x9e97b0)).child("Open")),
        );
    }

    let body = div()
        .flex()
        .flex_col()
        .gap(z(8.))
        .child(
            div().flex().flex_wrap().gap(z(5.)).children(["DuckDuckGo", "Brave", "Startpage", "SearXNG"].into_iter().map(|eng| {
                let is_sel = engine == eng;
                let e_s = cx.entity();
                pill_btn(
                    format!("dcp-pse-{eng}"),
                    eng,
                    if is_sel { gpui::rgb(0x7c3aed) } else { gpui::rgba(0xffffff16) },
                    gpui::rgb(0xffffff),
                )
                .on_click(move |_, _, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    h.config_mut().set_value("privateSearchEngine.desktop", "engine", serde_json::json!(eng));
                    let _ = h.save_config();
                    drop(h);
                    e_s.update(cx, |a, cx| {
                        a.parity_toast(format!("Search engine: {eng}"), cx);
                        cx.notify();
                    });
                })
            })),
        )
        .child(
            div()
                .id("dcp-pse-input")
                .px(z(8.))
                .py(z(6.))
                .rounded(z(6.))
                .bg(gpui::rgba(0xffffff10))
                .border_1()
                .border_color(gpui::rgba(0xffffff1c))
                .text_size(z(10.5))
                .text_color(gpui::rgb(0xa8a3b8))
                .cursor_pointer()
                .on_click(move |_, _, cx| {
                    let eng_c = eng_for_q.clone();
                    e_q.update(cx, |a, cx| {
                        open_form(
                            a,
                            format!("Private Search ({eng_c})"),
                            vec![crate::ui::modals::Field::new("Query".into(), "Search privately...".into(), String::new())],
                            "Search",
                            move |a, vals, cx| {
                                let q = vals.first().map(|x| x.trim().to_string()).unwrap_or_default();
                                if !q.is_empty() {
                                    let url = pse_build_url(&eng_c, &q);
                                    let mut h = phoenix_darkcord::host().write();
                                    let mut hist = h.config().get_string_list("privateSearchEngine.desktop", "history");
                                    hist.retain(|x| x != &q);
                                    hist.push(q);
                                    if hist.len() > 25 {
                                        let drain = hist.len() - 25;
                                        hist.drain(..drain);
                                    }
                                    h.config_mut().set_value("privateSearchEngine.desktop", "history", serde_json::json!(hist));
                                    let _ = h.save_config();
                                    drop(h);
                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(url.clone()));
                                    pse_open_url(&url);
                                    a.parity_toast(format!("Opened {eng_c} search in browser."), cx);
                                }
                                cx.notify();
                            },
                            cx,
                        );
                    });
                })
                .child(format!("Search privately with {engine}...")),
        )
        .when(!history.is_empty(), |d| {
            d.child(hist_box).child(
                div().flex().justify_end().child(
                    pill_btn("dcp-pse-clr", "Clear History", gpui::rgba(0xef444428), gpui::rgb(0xfca5a5)).on_click(move |_, _, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        h.config_mut().set_value("privateSearchEngine.desktop", "history", serde_json::json!(Vec::<String>::new()));
                        let _ = h.save_config();
                        drop(h);
                        e_clr.update(cx, |a, cx| {
                            a.parity_toast("Cleared search history.", cx);
                            cx.notify();
                        });
                    }),
                ),
            )
        });
    shell_card("dcp-pse", "Private Search", Some(engine), 360., e_cl, body)
}

fn render_toolbox(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let summary = phoenix_darkcord::settings_view::summary();
    let e_cl = cx.entity();
    let e_open = cx.entity();
    let e_logs = cx.entity();
    let e_perf = cx.entity();
    let body = div()
        .flex()
        .flex_col()
        .gap(z(8.))
        .child(
            div()
                .p(z(8.))
                .rounded(z(10.))
                .bg(gpui::rgba(0xffffff10))
                .text_size(z(12.))
                .text_color(gpui::rgb(0xd8d4e6))
                .child(format!("{} / {} cataloged plugins ported natively.", summary.ported, summary.total)),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .justify_end()
                .gap(z(6.))
                .child(
                    pill_btn("dcp-tb-perf", "FastDiscord", gpui::rgba(0xffffff16), gpui::rgb(0xf5f2ff)).on_click(move |_, _, cx| {
                        toggle(Popout::FastDiscord);
                        e_perf.update(cx, |_, cx| cx.notify());
                    }),
                )
                .child(
                    pill_btn("dcp-tb-logs", "Logs", gpui::rgba(0xffffff16), gpui::rgb(0xf5f2ff)).on_click(move |_, _, cx| {
                        close();
                        e_logs.update(cx, |a, cx| {
                            crate::ui::settings::open(a, cx);
                            if let Some(s) = a.settings.as_mut() {
                                s.page = crate::ui::settings::Page::DarkcordLogs;
                            }
                            cx.notify();
                        });
                    }),
                )
                .child(
                    pill_btn("dcp-tb-open", "Open Plugins", gpui::rgb(0x7c3aed), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                        close();
                        e_open.update(cx, |a, cx| {
                            crate::ui::settings::open(a, cx);
                            if let Some(s) = a.settings.as_mut() {
                                s.page = crate::ui::settings::Page::DarkcordPlugins;
                            }
                            cx.notify();
                        });
                    }),
                ),
        );
    shell_card("dcp-tb", "DARKCORD Toolbox", None, 320., e_cl, body)
}

fn render_vc_search(app: &PhoenixApp, cx: &mut Context<PhoenixApp>) -> AnyElement {
    let mut vcs: Vec<(crate::model::Id, String, String)> = app
        .channels
        .values()
        .filter(|ch| matches!(ch.kind, crate::model::ChannelKind::Voice | crate::model::ChannelKind::Stage))
        .take(24)
        .map(|ch| {
            let gn = ch.guild.and_then(|gid| app.guilds.iter().find(|g| g.id == gid)).map(|g| g.name.to_string()).unwrap_or_else(|| "DM / Call".to_string());
            (ch.id, ch.name.to_string(), gn)
        })
        .collect();
    vcs.sort_by(|x, y| x.2.cmp(&y.2).then(x.1.cmp(&y.1)));
    let e_cl = cx.entity();
    let mut list = div().id("dcp-vcs-list").flex().flex_col().gap(z(4.)).max_h(z(260.)).overflow_y_scroll();
    if vcs.is_empty() {
        list = list.child(div().text_size(z(11.)).text_color(gpui::rgb(0xa8a3b8)).child("No voice channels loaded yet."));
    } else {
        for (cid, cname, gname) in vcs {
            let e_j = cx.entity();
            let cn_t = cname.clone();
            list = list.child(
                div()
                    .w_full()
                    .px(z(8.))
                    .py(z(5.))
                    .rounded(z(8.))
                    .bg(gpui::rgba(0xffffff10))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(z(6.))
                    .child(
                        div().flex_1().min_w_0().flex().flex_col()
                            .child(div().text_size(z(11.)).font_weight(FontWeight::MEDIUM).text_color(gpui::rgb(0xf5f2ff)).text_ellipsis().child(cname))
                            .child(div().text_size(z(9.)).text_color(gpui::rgb(0xa8a3b8)).text_ellipsis().child(gname)),
                    )
                    .child(
                        pill_btn(format!("dcp-vcs-j-{}", cid.0), "Join", gpui::rgb(0x7c3aed), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                            e_j.update(cx, |a, cx| {
                                a.join_voice(Some(cid), cx);
                                a.parity_toast(format!("Joining {cn_t}..."), cx);
                            });
                            close();
                        }),
                    ),
            );
        }
    }
    shell_card("dcp-vcs", "Voice Channel Search", None, 320., e_cl, list)
}

fn render_soundpad(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let (out_dev, mic_dev, vol, mic_vol, monitor, clips) = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        (
            c.get_str("soundPad", "outputDevice", "Default output"),
            c.get_str("soundPad", "micDevice", "Default microphone"),
            c.get_str("soundPad", "volume", "80").parse::<u8>().unwrap_or(80).min(100),
            c.get_str("soundPad", "micVolume", "100").parse::<u8>().unwrap_or(100).min(100),
            c.get_bool("soundPad", "monitorLocally", false),
            c.get_string_list("soundPad", "clips"),
        )
    };
    let e_cl = cx.entity();
    let e_add = cx.entity();
    let e_stop = cx.entity();
    let e_mon = cx.entity();
    let e_vd = cx.entity();
    let e_vu = cx.entity();
    let e_md = cx.entity();
    let e_mu = cx.entity();

    let mut list = div()
        .id("dcp-sp-list")
        .flex()
        .flex_col()
        .gap(z(5.))
        .max_h(z(170.))
        .overflow_y_scroll();
    if clips.is_empty() {
        list = list.child(
            div()
                .p(z(12.))
                .text_size(z(10.5))
                .text_color(gpui::rgb(0x9e97b0))
                .child("Add an MP3, WAV, OGG, or another supported audio file."),
        );
    } else {
        for (i, clip) in clips.iter().enumerate() {
            let cp = clip.clone();
            let cd = clip.clone();
            let e_p = cx.entity();
            let e_d = cx.entity();
            let label = std::path::Path::new(clip)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| clip.clone());
            list = list.child(
                div()
                    .px(z(8.))
                    .py(z(5.))
                    .rounded(z(7.))
                    .bg(gpui::rgba(0xffffff0e))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(z(6.))
                    .child(div().flex_1().text_size(z(10.5)).text_color(gpui::rgb(0xf5f2ff)).text_ellipsis().child(label))
                    .child(
                        div().flex().gap(z(4.))
                            .child(pill_btn(format!("dcp-sp-p-{i}"), "Play", gpui::rgb(0x7c3aed), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                                phoenix_darkcord::soundcord_set_track(cp.clone(), "SoundPad".to_string(), cp.clone());
                                phoenix_darkcord::play_music_url(&cp, "soundPad");
                                e_p.update(cx, |_, cx| cx.notify());
                            }))
                            .child(pill_btn(format!("dcp-sp-d-{i}"), "×", gpui::rgba(0xef44442c), gpui::rgb(0xfca5a5)).on_click(move |_, _, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let mut v = h.config().get_string_list("soundPad", "clips");
                                v.retain(|x| x != &cd);
                                h.config_mut().set_value("soundPad", "clips", serde_json::json!(v));
                                let _ = h.save_config();
                                drop(h);
                                e_d.update(cx, |_, cx| cx.notify());
                            })),
                    ),
            );
        }
    }

    let body = div()
        .flex()
        .flex_col()
        .gap(z(8.))
        .child(div().text_size(z(10.)).text_color(gpui::rgb(0x9e97b0)).child("Play local audio files through a virtual microphone."))
        .child(
            div().p(z(7.)).rounded(z(7.)).bg(gpui::rgba(0xffffff0a)).flex().flex_col().gap(z(3.))
                .child(div().text_size(z(9.5)).text_color(gpui::rgb(0xb8b2c8)).child(format!("Output: {out_dev}")))
                .child(div().text_size(z(9.5)).text_color(gpui::rgb(0xb8b2c8)).child(format!("Mic: {mic_dev}"))),
        )
        .child(
            div().flex().items_center().justify_between()
                .child(div().text_size(z(10.)).text_color(gpui::rgb(0xe9e4f5)).child(format!("SoundPad Volume: {vol}%")))
                .child(
                    div().flex().gap(z(4.))
                        .child(pill_btn("dcp-sp-vd", "−", gpui::rgba(0xffffff16), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                            let nv = vol.saturating_sub(10);
                            let mut h = phoenix_darkcord::host().write();
                            h.config_mut().set_value("soundPad", "volume", serde_json::json!(nv.to_string()));
                            let _ = h.save_config();
                            drop(h);
                            e_vd.update(cx, |_, cx| cx.notify());
                        }))
                        .child(pill_btn("dcp-sp-vu", "+", gpui::rgba(0xffffff16), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                            let nv = vol.saturating_add(10).min(100);
                            let mut h = phoenix_darkcord::host().write();
                            h.config_mut().set_value("soundPad", "volume", serde_json::json!(nv.to_string()));
                            let _ = h.save_config();
                            drop(h);
                            e_vu.update(cx, |_, cx| cx.notify());
                        })),
                ),
        )
        .child(
            div().flex().items_center().justify_between()
                .child(div().text_size(z(10.)).text_color(gpui::rgb(0xe9e4f5)).child(format!("Mic Volume: {mic_vol}%")))
                .child(
                    div().flex().gap(z(4.))
                        .child(pill_btn("dcp-sp-md", "−", gpui::rgba(0xffffff16), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                            let nv = mic_vol.saturating_sub(10);
                            let mut h = phoenix_darkcord::host().write();
                            h.config_mut().set_value("soundPad", "micVolume", serde_json::json!(nv.to_string()));
                            let _ = h.save_config();
                            drop(h);
                            e_md.update(cx, |_, cx| cx.notify());
                        }))
                        .child(pill_btn("dcp-sp-mu", "+", gpui::rgba(0xffffff16), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                            let nv = mic_vol.saturating_add(10).min(100);
                            let mut h = phoenix_darkcord::host().write();
                            h.config_mut().set_value("soundPad", "micVolume", serde_json::json!(nv.to_string()));
                            let _ = h.save_config();
                            drop(h);
                            e_mu.update(cx, |_, cx| cx.notify());
                        })),
                ),
        )
        .child(
            div().flex().items_center().justify_between()
                .child(div().text_size(z(10.)).text_color(gpui::rgb(0xd8d4e6)).child("Monitor locally"))
                .child(pill_btn("dcp-sp-mon", if monitor { "ON" } else { "OFF" }, if monitor { gpui::rgb(0x23a55a) } else { gpui::rgba(0xffffff16) }, gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    h.config_mut().set_value("soundPad", "monitorLocally", serde_json::json!(!monitor));
                    let _ = h.save_config();
                    drop(h);
                    e_mon.update(cx, |_, cx| cx.notify());
                })),
        )
        .child(
            div().flex().gap(z(6.))
                .child(pill_btn("dcp-sp-add", "Add audio", gpui::rgb(0x7c3aed), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                    e_add.update(cx, |_a, cx| {
                        let rx = cx.prompt_for_paths(gpui::PathPromptOptions {
                            files: true,
                            directories: false,
                            multiple: true,
                            prompt: Some("Select audio file(s) for SoundPad".into()),
                        });
                        cx.spawn(async move |this, cx| {
                            if let Ok(Ok(Some(paths))) = rx.await {
                                let mut added = 0usize;
                                {
                                    let mut h = phoenix_darkcord::host().write();
                                    let mut cur = h.config().get_string_list("soundPad", "clips");
                                    for p in paths {
                                        let s = p.to_string_lossy().to_string();
                                        if !s.is_empty() && !cur.iter().any(|x| x == &s) {
                                            cur.push(s);
                                            added += 1;
                                        }
                                    }
                                    h.config_mut().set_value("soundPad", "clips", serde_json::json!(cur));
                                    let _ = h.save_config();
                                }
                                let _ = this.update(cx, |a, cx| {
                                    if added > 0 {
                                        a.parity_toast(format!("Added {added} audio clip(s) to SoundPad."), cx);
                                    }
                                    cx.notify();
                                });
                            }
                        }).detach();
                    });
                }))
                .child(pill_btn("dcp-sp-url", "URL", gpui::rgba(0xffffff1a), gpui::rgb(0xf5f2ff)).on_click({
                    let e_url = cx.entity();
                    move |_, _, cx| {
                        e_url.update(cx, |a, cx| {
                            open_form(
                                a,
                                "Add Audio URL",
                                vec![crate::ui::modals::Field::new("Audio URL".into(), "https://.../sound.mp3".into(), String::new())],
                                "Add",
                                move |a, vals, cx| {
                                    let v = vals.first().map(|x| x.trim().to_string()).unwrap_or_default();
                                    if !v.is_empty() {
                                        let mut h = phoenix_darkcord::host().write();
                                        let mut cur = h.config().get_string_list("soundPad", "clips");
                                        if !cur.iter().any(|x| x == &v) { cur.push(v); }
                                        h.config_mut().set_value("soundPad", "clips", serde_json::json!(cur));
                                        let _ = h.save_config();
                                        drop(h);
                                        a.parity_toast("Added audio URL to SoundPad.", cx);
                                    }
                                    cx.notify();
                                },
                                cx,
                            );
                        });
                    }
                }))
                .child(pill_btn("dcp-sp-stop", "Stop all", gpui::rgba(0xef44442c), gpui::rgb(0xfca5a5)).on_click(move |_, _, cx| {
                    phoenix_darkcord::soundcord_clear();
                    e_stop.update(cx, |a, cx| {
                        a.parity_toast("Stopped all SoundPad audio.", cx);
                        cx.notify();
                    });
                })),
        )
        .child(list);
    shell_card("dcp-sp", "SoundPad", Some(format!("{} clips", clips.len())), 400., e_cl, body)
}

fn render_event_logs(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let dir = phoenix_darkcord::message_logs_dir().display().to_string();
    let e_cl = cx.entity();
    let e_exp = cx.entity();
    let e_clr = cx.entity();
    let body = div()
        .flex()
        .flex_col()
        .gap(z(8.))
        .child(div().p(z(8.)).rounded(z(10.)).bg(gpui::rgba(0xffffff10)).text_size(z(10.)).text_color(gpui::rgb(0xd8d4e6)).child(dir))
        .child(
            div().flex().gap(z(6.))
                .child(pill_btn("dcp-el-open", "Folder", gpui::rgba(0xffffff16), gpui::rgb(0xf5f2ff)).on_click(|_, _, _| { phoenix_darkcord::open_message_logs_folder(); }))
                .child(pill_btn("dcp-el-exp", "Export JSON", gpui::rgb(0x7c3aed), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                    let res = phoenix_darkcord::export_message_logs_json();
                    e_exp.update(cx, |a, cx| match res {
                        Ok(p) => a.parity_toast(format!("Exported: {}", p.display()), cx),
                        Err(_) => a.parity_toast("Export failed.", cx),
                    });
                }))
                .child(pill_btn("dcp-el-clr", "Clear", gpui::rgb(0xda373c), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                    phoenix_darkcord::clear_message_logs();
                    e_clr.update(cx, |a, cx| a.parity_toast("Cleared event logs.", cx));
                })),
        );
    shell_card("dcp-el", "Event Logs", None, 320., e_cl, body)
}

fn render_share_perms(app: &PhoenixApp, cx: &mut Context<PhoenixApp>) -> AnyElement {
    let guild_opt = app.sel.guild.and_then(|gid| app.guilds.iter().find(|g| g.id == gid));
    let ch_opt = app.sel.channel.and_then(|cid| app.channels.get(&cid));
    let (g_name, g_id, g_members) = guild_opt
        .map(|g| (g.name.to_string(), g.id.0.to_string(), g.member_count.unwrap_or(0)))
        .unwrap_or_else(|| ("DM / Home".to_string(), "none".to_string(), 0));
    let (c_name, c_id, c_kind, c_topic, c_vc) = ch_opt
        .map(|c| {
            (
                c.name.to_string(),
                c.id.0.to_string(),
                format!("{:?}", c.kind),
                c.topic.as_ref().map(|t| t.to_string()).unwrap_or_default(),
                c.voice_users.len(),
            )
        })
        .unwrap_or_else(|| ("None".to_string(), "none".to_string(), "Unknown".to_string(), String::new(), 0));

    let json_snap = serde_json::json!({
        "guild": { "name": g_name, "id": g_id, "memberCount": g_members },
        "channel": { "name": c_name, "id": c_id, "kind": c_kind, "topic": c_topic, "voiceUsers": c_vc },
    })
    .to_string();
    let md_snap = format!(
        "**Server:** {g_name} (`{g_id}`, {g_members} members)\n**Channel:** #{c_name} (`{c_id}`, {c_kind})\n**Voice Users:** {c_vc}"
    );
    let file_id = c_id.clone();
    let file_json = json_snap.clone();

    let e_cl = cx.entity();
    let e_cpj = cx.entity();
    let e_cpm = cx.entity();
    let e_sv = cx.entity();

    let body = div()
        .flex()
        .flex_col()
        .gap(z(8.))
        .child(
            div()
                .p(z(8.))
                .rounded(z(10.))
                .bg(gpui::rgba(0xffffff10))
                .flex()
                .flex_col()
                .gap(z(4.))
                .child(div().text_size(z(11.5)).font_weight(FontWeight::SEMIBOLD).text_color(gpui::rgb(0xf5f2ff)).child(format!("{g_name} · #{c_name}")))
                .child(div().text_size(z(9.5)).text_color(gpui::rgb(0xa8a3b8)).child(format!("Guild ID: {g_id}  ·  Members: {g_members}")))
                .child(div().text_size(z(9.5)).text_color(gpui::rgb(0xa8a3b8)).child(format!("Channel ID: {c_id}  ·  Type: {c_kind}  ·  In VC: {c_vc}")))
                .when(!c_topic.is_empty(), |d| {
                    d.child(div().text_size(z(9.5)).text_color(gpui::rgb(0xd8d4e6)).text_ellipsis().child(format!("Topic: {c_topic}")))
                }),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .justify_end()
                .gap(z(6.))
                .child(pill_btn("dcp-shr-md", "Copy Markdown", gpui::rgba(0xffffff16), gpui::rgb(0xf5f2ff)).on_click(move |_, _, cx| {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(md_snap.clone()));
                    e_cpm.update(cx, |a, cx| a.parity_toast("Copied SharePerms Markdown.", cx));
                }))
                .child(pill_btn("dcp-shr-cp", "Copy JSON", gpui::rgb(0x7c3aed), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(json_snap.clone()));
                    e_cpj.update(cx, |a, cx| a.parity_toast("Copied SharePerms JSON.", cx));
                }))
                .child(pill_btn("dcp-shr-sv", "Export JSON", gpui::rgba(0x23a55a44), gpui::rgb(0x4ade80)).on_click(move |_, _, cx| {
                    let dir = phoenix_darkcord::darkcord_data_dir().join("exports");
                    let _ = std::fs::create_dir_all(&dir);
                    let path = dir.join(format!("share_perms_{file_id}.json"));
                    let ok = std::fs::write(&path, file_json.as_bytes()).is_ok();
                    e_sv.update(cx, |a, cx| a.parity_toast(if ok { format!("Saved {}", path.display()) } else { "Export failed.".into() }, cx));
                })),
        );
    shell_card("dcp-shr", "SharePerms", Some(c_kind), 380., e_cl, body)
}

fn render_word_bomb(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let syl = phoenix_darkcord::host().read().config().get_str("wordBomb", "syllable", "");
    let e_cl = cx.entity();
    let body = div().p(z(8.)).rounded(z(10.)).bg(gpui::rgba(0xffffff10)).text_size(z(12.)).text_color(gpui::rgb(0xd8d4e6))
        .child(if syl.is_empty() { "No syllable saved yet.".to_string() } else { format!("Active syllable: {syl}") });
    shell_card("dcp-wb", "Word Bomb", None, 280., e_cl, body)
}

fn render_export_dm(app: &PhoenixApp, cx: &mut Context<PhoenixApp>) -> AnyElement {
    let ch_id = app.sel.channel.map(|id| id.0.to_string()).unwrap_or_else(|| "none".to_string());
    let msgs_slice = app.sel.channel.and_then(|cid| app.messages.get(&cid)).map(|cm| cm.msgs.as_slice()).unwrap_or(&[]);
    let msg_count = msgs_slice.len();
    let export_text: String = msgs_slice.iter().take(500).map(|m| {
        let author = m.author_nick.as_deref().map(|s| s.to_string()).unwrap_or_else(|| crate::ui::sidebar::voice_user_name(app, m.author).to_string());
        format!("[{}] {}: {}", m.timestamp, author, m.content)
    }).collect::<Vec<_>>().join("\n");
    let e_cl = cx.entity();
    let e_cp = cx.entity();
    let e_sv = cx.entity();
    let body_cp = export_text.clone();
    let body_sv = export_text;
    let body = div()
        .flex()
        .flex_col()
        .gap(z(8.))
        .child(div().p(z(8.)).rounded(z(10.)).bg(gpui::rgba(0xffffff10)).text_size(z(11.)).text_color(gpui::rgb(0xd8d4e6)).child(format!("Channel {ch_id} · {msg_count} loaded messages")))
        .child(
            div().flex().gap(z(6.))
                .child(pill_btn("dcp-edm-cp", "Copy Text", gpui::rgba(0xffffff16), gpui::rgb(0xf5f2ff)).on_click(move |_, _, cx| {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(body_cp.clone()));
                    e_cp.update(cx, |a, cx| a.parity_toast("Copied messages.", cx));
                }))
                .child(pill_btn("dcp-edm-sv", "Save .txt", gpui::rgb(0x7c3aed), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                    let dir = phoenix_darkcord::darkcord_data_dir().join("exports");
                    let _ = std::fs::create_dir_all(&dir);
                    let path = dir.join(format!("chat_{ch_id}.txt"));
                    let ok = std::fs::write(&path, body_sv.as_bytes()).is_ok();
                    e_sv.update(cx, |a, cx| a.parity_toast(if ok { format!("Saved {}", path.display()) } else { "Save failed.".to_string() }, cx));
                })),
        );
    shell_card("dcp-edm", "Export DM", None, 320., e_cl, body)
}

fn render_passcode_lock(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let (locked, pin, timeout_mins) = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        (
            c.get_bool("passcodeLock", "locked", false),
            c.get_str("passcodeLock", "pin", ""),
            c.get_str("passcodeLock", "autoLockMins", "0"),
        )
    };
    let has_pin = !pin.is_empty();
    let pin_check = pin.clone();
    let pin_cur = pin.clone();
    let e_cl = cx.entity();
    let e_set = cx.entity();
    let e_tog = cx.entity();
    let e_tmo = cx.entity();
    let e_clr = cx.entity();

    let tmo_label = match timeout_mins.as_str() {
        "1" => "Auto-lock: 1m",
        "5" => "Auto-lock: 5m",
        "15" => "Auto-lock: 15m",
        _ => "Auto-lock: Off",
    };

    let body = div()
        .flex()
        .flex_col()
        .gap(z(8.))
        .child(
            div()
                .p(z(8.))
                .rounded(z(8.))
                .bg(if locked { gpui::rgba(0xef444424) } else { gpui::rgba(0xffffff0e) })
                .border_1()
                .border_color(if locked { gpui::rgba(0xef444466) } else { gpui::rgba(0xffffff16) })
                .flex()
                .flex_col()
                .gap(z(3.))
                .child(div().text_size(z(11.)).font_weight(FontWeight::SEMIBOLD).text_color(gpui::rgb(0xf5f2ff)).child(if locked { "App is LOCKED" } else if has_pin { "PIN configured & armed" } else { "No PIN set yet" }))
                .child(div().text_size(z(9.5)).text_color(gpui::rgb(0xa8a3b8)).child(if has_pin { "Unlock requires entering your saved PIN." } else { "Click Set PIN to configure a passcode." })),
        )
        .child(
            div().flex().flex_wrap().gap(z(6.))
                .child(pill_btn("dcp-pl-set", if has_pin { "Change PIN" } else { "Set PIN" }, gpui::rgb(0x7c3aed), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                    let init = pin_cur.clone();
                    e_set.update(cx, |a, cx| {
                        open_form(
                            a,
                            "Configure Passcode PIN",
                            vec![crate::ui::modals::Field::new("PIN (4-12 chars)".into(), "Enter PIN...".into(), init)],
                            "Save PIN",
                            move |a, vals, cx| {
                                let v = vals.first().map(|x| x.trim().to_string()).unwrap_or_default();
                                if v.len() < 4 {
                                    a.parity_toast("PIN must be at least 4 characters.", cx);
                                } else {
                                    let mut h = phoenix_darkcord::host().write();
                                    h.config_mut().set_value("passcodeLock", "pin", serde_json::json!(v));
                                    h.set_enabled("passcodeLock", true);
                                    let _ = h.save_config();
                                    drop(h);
                                    a.parity_toast("Saved Passcode PIN.", cx);
                                }
                                cx.notify();
                            },
                            cx,
                        );
                    });
                }))
                .child(pill_btn("dcp-pl-tog", if locked { "Unlock" } else { "Lock Now" }, if locked { gpui::rgb(0x23a55a) } else { gpui::rgba(0xffffff18) }, gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                    if locked && has_pin {
                        let expected = pin_check.clone();
                        e_tog.update(cx, |a, cx| {
                            open_form(
                                a,
                                "Unlock Passcode Lock",
                                vec![crate::ui::modals::Field::new("Enter PIN".into(), "Your PIN...".into(), String::new())],
                                "Unlock",
                                move |a, vals, cx| {
                                    let entered = vals.first().map(|x| x.trim().to_string()).unwrap_or_default();
                                    if entered == expected {
                                        let mut h = phoenix_darkcord::host().write();
                                        h.config_mut().set_value("passcodeLock", "locked", serde_json::json!(false));
                                        let _ = h.save_config();
                                        drop(h);
                                        a.parity_toast("Unlocked Passcode Lock.", cx);
                                    } else {
                                        a.parity_toast("Incorrect PIN.", cx);
                                    }
                                    cx.notify();
                                },
                                cx,
                            );
                        });
                    } else {
                        let next = !locked;
                        let mut h = phoenix_darkcord::host().write();
                        h.config_mut().set_value("passcodeLock", "locked", serde_json::json!(next));
                        let _ = h.save_config();
                        drop(h);
                        e_tog.update(cx, |a, cx| {
                            a.parity_toast(if next { "Passcode Lock ON." } else { "Passcode Lock OFF." }, cx);
                            cx.notify();
                        });
                    }
                }))
                .child(pill_btn("dcp-pl-tmo", tmo_label, gpui::rgba(0xffffff14), gpui::rgb(0xd8d4e6)).on_click(move |_, _, cx| {
                    let next = match timeout_mins.as_str() {
                        "0" => "1",
                        "1" => "5",
                        "5" => "15",
                        _ => "0",
                    };
                    let mut h = phoenix_darkcord::host().write();
                    h.config_mut().set_value("passcodeLock", "autoLockMins", serde_json::json!(next));
                    let _ = h.save_config();
                    drop(h);
                    e_tmo.update(cx, |_, cx| cx.notify());
                }))
                .child(pill_btn("dcp-pl-clr", "Clear PIN", gpui::rgb(0xda373c), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    h.config_mut().set_value("passcodeLock", "pin", serde_json::json!(""));
                    h.config_mut().set_value("passcodeLock", "locked", serde_json::json!(false));
                    let _ = h.save_config();
                    drop(h);
                    e_clr.update(cx, |a, cx| {
                        a.parity_toast("Cleared Passcode PIN.", cx);
                        cx.notify();
                    });
                })),
        );
    shell_card("dcp-pl", "Passcode Lock", Some(if locked { "LOCKED".to_string() } else { "OPEN".to_string() }), 360., e_cl, body)
}

fn render_prev_names(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let entries = phoenix_darkcord::host().read().config().get_string_list("PrevNames", "entries");
    let e_cl = cx.entity();
    let e_clr = cx.entity();
    let mut list = div().id("dcp-pn-list").flex().flex_col().gap(z(4.)).max_h(z(200.)).overflow_y_scroll();
    if entries.is_empty() {
        list = list.child(div().p(z(8.)).text_size(z(11.)).text_color(gpui::rgb(0xa8a3b8)).child("No previous names recorded yet."));
    } else {
        for (i, item) in entries.iter().rev().take(20).enumerate() {
            let ic = item.clone();
            let e_cp = cx.entity();
            list = list.child(
                div().id(format!("dcp-pn-{i}")).px(z(8.)).py(z(5.)).rounded(z(8.)).bg(gpui::rgba(0xffffff10))
                    .flex().items_center().justify_between().gap(z(6.))
                    .child(div().text_size(z(11.)).text_color(gpui::rgb(0xf5f2ff)).text_ellipsis().flex_1().child(item.clone()))
                    .child(pill_btn(format!("dcp-pn-c-{i}"), "Copy", gpui::rgba(0xffffff16), gpui::rgb(0xd8d4e6)).on_click(move |_, _, cx| {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(ic.clone()));
                        e_cp.update(cx, |a, cx| a.parity_toast("Copied previous name.", cx));
                    })),
            );
        }
    }
    let body = div().flex().flex_col().gap(z(8.))
        .child(list)
        .child(div().flex().justify_end().child(
            pill_btn("dcp-pn-clr", "Clear", gpui::rgb(0xda373c), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                let mut h = phoenix_darkcord::host().write();
                h.config_mut().set_value("PrevNames", "entries", serde_json::json!(Vec::<String>::new()));
                let _ = h.save_config();
                drop(h);
                e_clr.update(cx, |a, cx| { a.parity_toast("Cleared PrevNames history.", cx); cx.notify(); });
            }),
        ));
    shell_card("dcp-pn", "PrevNames", Some(format!("{}", entries.len())), 350., e_cl, body)
}

fn render_save_them(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let base = phoenix_darkcord::darkcord_data_dir();
    let mut files: Vec<(String, std::path::PathBuf)> = Vec::new();
    for sub in ["savethem", "saved-profiles"] {
        let dir = base.join(sub);
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for entry in rd.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.ends_with(".json") {
                    files.push((name, entry.path()));
                }
            }
        }
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let e_cl = cx.entity();
    let mut list = div().id("dcp-st-list").flex().flex_col().gap(z(4.)).max_h(z(200.)).overflow_y_scroll();
    if files.is_empty() {
        list = list.child(div().p(z(8.)).text_size(z(11.)).text_color(gpui::rgb(0xa8a3b8)).child("No saved profiles yet. Right-click a user -> Save to SaveThem."));
    } else {
        for (i, (fname, fpath)) in files.iter().take(20).enumerate() {
            let fpath = fpath.clone();
            let e_cp = cx.entity();
            list = list.child(
                div().px(z(8.)).py(z(5.)).rounded(z(8.)).bg(gpui::rgba(0xffffff10))
                    .flex().items_center().justify_between().gap(z(6.))
                    .child(div().text_size(z(11.)).text_color(gpui::rgb(0xf5f2ff)).text_ellipsis().flex_1().child(fname.clone()))
                    .child(pill_btn(format!("dcp-st-c-{i}"), "Copy", gpui::rgba(0xffffff16), gpui::rgb(0xd8d4e6)).on_click(move |_, _, cx| {
                        let txt = std::fs::read_to_string(&fpath).unwrap_or_default();
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(txt));
                        e_cp.update(cx, |a, cx| a.parity_toast("Copied saved profile JSON.", cx));
                    })),
            );
        }
    }
    shell_card("dcp-st", "SaveThem", Some(format!("{} saved", files.len())), 350., e_cl, list)
}

fn render_secure_bookmarks(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let items = phoenix_darkcord::host().read().config().get_string_list("SecureBookmarks", "items");
    let e_cl = cx.entity();
    let e_add = cx.entity();
    let mut list = div().id("dcp-sb-list").flex().flex_col().gap(z(4.)).max_h(z(190.)).overflow_y_scroll();
    if items.is_empty() {
        list = list.child(div().p(z(8.)).text_size(z(11.)).text_color(gpui::rgb(0xa8a3b8)).child("No bookmarks saved yet."));
    } else {
        for (i, item) in items.iter().enumerate() {
            let ic = item.clone();
            let ir = item.clone();
            let e_cp = cx.entity();
            let e_rm = cx.entity();
            list = list.child(
                div().px(z(8.)).py(z(5.)).rounded(z(8.)).bg(gpui::rgba(0xffffff10))
                    .flex().items_center().justify_between().gap(z(6.))
                    .child(div().text_size(z(11.)).text_color(gpui::rgb(0xf5f2ff)).text_ellipsis().flex_1().child(item.clone()))
                    .child(pill_btn(format!("dcp-sb-c-{i}"), "Copy", gpui::rgba(0xffffff16), gpui::rgb(0xd8d4e6)).on_click(move |_, _, cx| {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(ic.clone()));
                        e_cp.update(cx, |a, cx| a.parity_toast("Copied bookmark.", cx));
                    }))
                    .child(pill_btn(format!("dcp-sb-r-{i}"), "×", gpui::rgba(0xffffff16), gpui::rgb(0xffb4c1)).on_click(move |_, _, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let mut b = h.config().get_string_list("SecureBookmarks", "items");
                        b.retain(|x| x != &ir);
                        h.config_mut().set_value("SecureBookmarks", "items", serde_json::json!(b));
                        let _ = h.save_config();
                        drop(h);
                        e_rm.update(cx, |_, cx| cx.notify());
                    })),
            );
        }
    }
    let body = div().flex().flex_col().gap(z(8.))
        .child(list)
        .child(div().flex().justify_end().child(
            pill_btn("dcp-sb-add", "+ Add Bookmark", gpui::rgb(0x7c3aed), gpui::rgb(0xffffff)).on_click(move |_, _, _cx| {
                let ee_s = e_add.clone();
                crate::actions::open_modal(
                    crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                        title: gpui::SharedString::from("Add Secure Bookmark"),
                        subtitle: Some(gpui::SharedString::from("Save a URL, message link, or user ID.")),
                        fields: vec![crate::ui::modals::Field::new("Bookmark".into(), "https://discord.com/channels/...".into(), String::new())],
                        choices: Vec::new(),
                        choice: None,
                        check: None,
                        submit: gpui::SharedString::from("Save"),
                        danger: false,
                        preview: None,
                        width: 420.,
                        on_submit: std::rc::Rc::new(move |a, vals, _, cx| {
                            let val = vals.first().map(|x| x.trim().to_string()).unwrap_or_default();
                            if !val.is_empty() {
                                let mut h = phoenix_darkcord::host().write();
                                let mut b = h.config().get_string_list("SecureBookmarks", "items");
                                if !b.contains(&val) { b.push(val); }
                                h.config_mut().set_value("SecureBookmarks", "items", serde_json::json!(b));
                                h.set_enabled("SecureBookmarks", true);
                                let _ = h.save_config();
                            }
                            crate::actions::close_modal();
                            { a.parity_toast("Added Secure Bookmark.", cx); cx.notify(); };
                        }),
                    }),
                    None,
                );
            }),
        ));
    shell_card("dcp-sb", "Secure Bookmarks", Some(format!("{}", items.len())), 360., e_cl, body)
}

fn render_bulk_friend_remove(app: &PhoenixApp, cx: &mut Context<PhoenixApp>) -> AnyElement {
    let selected = phoenix_darkcord::host().read().config().get_string_list("bulkFriendRemove", "selected");
    let e_cl = cx.entity();
    let e_clr = cx.entity();
    let mut users: Vec<(String, String)> = app.users.values().take(25).map(|u| (u.id.0.to_string(), u.display_name.to_string())).collect();
    users.sort_by(|a, b| a.1.cmp(&b.1));
    let mut list = div().id("dcp-bfr-list").flex().flex_col().gap(z(3.)).max_h(z(190.)).overflow_y_scroll();
    for (i, (uid, uname)) in users.into_iter().enumerate() {
        let checked = selected.contains(&uid);
        let uid_t = uid.clone();
        let e_tg = cx.entity();
        list = list.child(
            div().id(format!("dcp-bfr-{i}")).px(z(8.)).py(z(4.)).rounded(z(6.))
                .bg(if checked { gpui::rgba(0xda373c44) } else { gpui::rgba(0xffffff0e) })
                .cursor_pointer().flex().items_center().justify_between()
                .on_click(move |_, _, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    let mut sel = h.config().get_string_list("bulkFriendRemove", "selected");
                    if sel.contains(&uid_t) { sel.retain(|x| x != &uid_t); } else { sel.push(uid_t.clone()); }
                    h.config_mut().set_value("bulkFriendRemove", "selected", serde_json::json!(sel));
                    let _ = h.save_config();
                    drop(h);
                    e_tg.update(cx, |_, cx| cx.notify());
                })
                .child(user_chip(format!("dcp-bfr-u-{i}"), app, uid.parse::<u64>().unwrap_or(0), uname, 20., cx))
                .child(div().text_size(z(10.)).text_color(gpui::rgb(if checked { 0xfca5a5 } else { 0x6b647d })).child(if checked { "✓" } else { "○" })),
        );
    }
    let body = div().flex().flex_col().gap(z(8.))
        .child(list)
        .child(div().flex().items_center().justify_between()
            .child(div().text_size(z(11.)).text_color(gpui::rgb(0xa8a3b8)).child(format!("{} queued", selected.len())))
            .child(pill_btn("dcp-bfr-clr", "Clear Queue", gpui::rgba(0xffffff16), gpui::rgb(0xf5f2ff)).on_click(move |_, _, cx| {
                let mut h = phoenix_darkcord::host().write();
                h.config_mut().set_value("bulkFriendRemove", "selected", serde_json::json!(Vec::<String>::new()));
                let _ = h.save_config();
                drop(h);
                e_clr.update(cx, |a, cx| { a.parity_toast("Cleared BulkFriendRemove queue.", cx); cx.notify(); });
            })));
    shell_card("dcp-bfr", "Bulk Friend Remove", Some(format!("{} sel", selected.len())), 350., e_cl, body)
}

fn render_in_role(app: &PhoenixApp, cx: &mut Context<PhoenixApp>) -> AnyElement {
    let e_cl = cx.entity();
    let mut list = div().id("dcp-ir-list").flex().flex_col().gap(z(4.)).max_h(z(210.)).overflow_y_scroll();
    for (i, g) in app.guilds.iter().take(15).enumerate() {
        let ch_count = app.channels.values().filter(|c| c.guild == Some(g.id)).count();
        let vc_live: usize = app.channels.values().filter(|c| c.guild == Some(g.id)).map(|c| c.voice_users.len()).sum();
        list = list.child(
            div().id(format!("dcp-ir-{i}")).px(z(8.)).py(z(6.)).rounded(z(8.)).bg(gpui::rgba(0xffffff10))
                .flex().items_center().justify_between()
                .child(div().text_size(z(11.)).text_color(gpui::rgb(0xf5f2ff)).text_ellipsis().child(g.name.to_string()))
                .child(div().text_size(z(10.)).text_color(gpui::rgb(0xa8a3b8)).child(format!("{ch_count} ch · {vc_live} vc"))),
        );
    }
    shell_card("dcp-ir", "InRole Inspector", Some(format!("{} servers", app.guilds.len())), 350., e_cl, list)
}

fn render_login_with_token(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let has_tok = !phoenix_darkcord::host().read().config().get_str("loginWithToken", "lastHint", "").is_empty();
    let e_cl = cx.entity();
    let e_clr = cx.entity();
    let body = div().flex().flex_col().gap(z(8.))
        .child(div().p(z(8.)).rounded(z(10.)).bg(gpui::rgba(0xffffff10)).text_size(z(11.)).text_color(gpui::rgb(0xd8d4e6))
            .child(if has_tok { "Token hint saved (redacted for safety)." } else { "Use the Login screen to sign in securely with a session token. Tokens are never logged in plaintext." }))
        .child(div().flex().justify_end().child(
            pill_btn("dcp-lwt-clr", "Clear Hint", gpui::rgb(0xda373c), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                let mut h = phoenix_darkcord::host().write();
                h.config_mut().set_value("loginWithToken", "lastHint", serde_json::json!(""));
                let _ = h.save_config();
                drop(h);
                e_clr.update(cx, |a, cx| { a.parity_toast("Cleared token hint.", cx); cx.notify(); });
            }),
        ));
    shell_card("dcp-lwt", "Login With Token", None, 330., e_cl, body)
}

fn render_custom_stream(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let (res, fps, bitrate) = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        (
            c.get_str("customStream", "resolution", "1080p"),
            c.get_str("customStream", "fps", "60"),
            c.get_str("customStream", "bitrateKbps", "6000"),
        )
    };
    let e_cl = cx.entity();
    let e_r = cx.entity();
    let e_f = cx.entity();
    let e_b = cx.entity();
    let body = div().flex().flex_col().gap(z(8.))
        .child(div().text_size(z(10.5)).text_color(gpui::rgb(0xa8a3b8)).child("Resolution"))
        .child(div().flex().flex_wrap().gap(z(5.)).children(["720p", "1080p", "1440p", "Source"].into_iter().map(|r| {
            let sel = res == r;
            let ec = e_r.clone();
            pill_btn(format!("dcp-cs-r-{r}"), r, if sel { gpui::rgb(0x7c3aed) } else { gpui::rgba(0xffffff16) }, gpui::rgb(0xffffff))
                .on_click(move |_, _, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    h.config_mut().set_value("customStream", "resolution", serde_json::json!(r));
                    h.set_enabled("customStream", true);
                    let _ = h.save_config();
                    drop(h);
                    ec.update(cx, |a, cx| { a.parity_toast(format!("Stream resolution -> {r}"), cx); cx.notify(); });
                })
        })))
        .child(div().text_size(z(10.5)).text_color(gpui::rgb(0xa8a3b8)).child("Frame Rate (FPS)"))
        .child(div().flex().flex_wrap().gap(z(5.)).children(["30", "60", "120", "144"].into_iter().map(|f| {
            let sel = fps == f;
            let ec = e_f.clone();
            pill_btn(format!("dcp-cs-f-{f}"), format!("{f} fps"), if sel { gpui::rgb(0x7c3aed) } else { gpui::rgba(0xffffff16) }, gpui::rgb(0xffffff))
                .on_click(move |_, _, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    h.config_mut().set_value("customStream", "fps", serde_json::json!(f));
                    h.set_enabled("customStream", true);
                    let _ = h.save_config();
                    drop(h);
                    ec.update(cx, |a, cx| { a.parity_toast(format!("Stream FPS -> {f}"), cx); cx.notify(); });
                })
        })))
        .child(div().text_size(z(10.5)).text_color(gpui::rgb(0xa8a3b8)).child("Bitrate (kbps)"))
        .child(div().flex().flex_wrap().gap(z(5.)).children(["2500", "4500", "6000", "8000", "12000"].into_iter().map(|b| {
            let sel = bitrate == b;
            let ec = e_b.clone();
            pill_btn(format!("dcp-cs-b-{b}"), b, if sel { gpui::rgb(0x7c3aed) } else { gpui::rgba(0xffffff16) }, gpui::rgb(0xffffff))
                .on_click(move |_, _, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    h.config_mut().set_value("customStream", "bitrateKbps", serde_json::json!(b));
                    h.set_enabled("customStream", true);
                    let _ = h.save_config();
                    drop(h);
                    ec.update(cx, |a, cx| { a.parity_toast(format!("Stream bitrate -> {b} kbps"), cx); cx.notify(); });
                })
        })));
    shell_card("dcp-cs", "Custom Stream", Some(format!("{res} {fps}fps")), 340., e_cl, body)
}

fn render_spatial_audio(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let (on, width, preset) = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        (
            c.is_enabled("spatialAudio"),
            c.get_str("spatialAudio", "width", "70"),
            c.get_str("spatialAudio", "preset", "Studio"),
        )
    };
    let e_cl = cx.entity();
    let e_tg = cx.entity();
    let e_p = cx.entity();
    let e_w = cx.entity();
    let body = div().flex().flex_col().gap(z(8.))
        .child(div().flex().items_center().justify_between()
            .child(div().text_size(z(11.5)).text_color(gpui::rgb(0xf5f2ff)).child("Spatial Audio Engine"))
            .child(pill_btn("dcp-sa-tg", if on { "ON" } else { "OFF" }, if on { gpui::rgb(0x7c3aed) } else { gpui::rgba(0xffffff1a) }, gpui::rgb(0xffffff))
                .on_click(move |_, _, cx| {
                    let next = { let mut h = phoenix_darkcord::host().write(); let n = !h.config().is_enabled("spatialAudio"); h.set_enabled("spatialAudio", n); let _ = h.save_config(); n };
                    e_tg.update(cx, |a, cx| { a.parity_toast(format!("Spatial Audio: {}", if next { "ON" } else { "OFF" }), cx); cx.notify(); });
                })))
        .child(div().text_size(z(10.5)).text_color(gpui::rgb(0xa8a3b8)).child("Preset"))
        .child(div().flex().flex_wrap().gap(z(5.)).children(["Studio", "Concert", "Wide", "Headset"].into_iter().map(|p| {
            let sel = preset == p;
            let ec = e_p.clone();
            pill_btn(format!("dcp-sa-p-{p}"), p, if sel { gpui::rgb(0x7c3aed) } else { gpui::rgba(0xffffff16) }, gpui::rgb(0xffffff))
                .on_click(move |_, _, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    h.config_mut().set_value("spatialAudio", "preset", serde_json::json!(p));
                    let _ = h.save_config();
                    drop(h);
                    ec.update(cx, |_, cx| cx.notify());
                })
        })))
        .child(div().text_size(z(10.5)).text_color(gpui::rgb(0xa8a3b8)).child(format!("Stereo Width: {width}%")))
        .child(div().flex().flex_wrap().gap(z(5.)).children(["25", "50", "70", "90", "100"].into_iter().map(|w| {
            let sel = width == w;
            let ec = e_w.clone();
            pill_btn(format!("dcp-sa-w-{w}"), format!("{w}%"), if sel { gpui::rgb(0x7c3aed) } else { gpui::rgba(0xffffff16) }, gpui::rgb(0xffffff))
                .on_click(move |_, _, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    h.config_mut().set_value("spatialAudio", "width", serde_json::json!(w));
                    let _ = h.save_config();
                    drop(h);
                    ec.update(cx, |_, cx| cx.notify());
                })
        })));
    shell_card("dcp-sa", "Spatial Audio", Some(preset), 330., e_cl, body)
}

fn render_voice_messages(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let (on, max_secs, fmt) = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        (
            c.is_enabled("voiceMessages"),
            c.get_str("voiceMessages", "maxSeconds", "60"),
            c.get_str("voiceMessages", "format", "ogg"),
        )
    };
    let e_cl = cx.entity();
    let e_tg = cx.entity();
    let e_m = cx.entity();
    let e_f = cx.entity();
    let body = div().flex().flex_col().gap(z(8.))
        .child(div().flex().items_center().justify_between()
            .child(div().text_size(z(11.5)).text_color(gpui::rgb(0xf5f2ff)).child("Voice Messages"))
            .child(pill_btn("dcp-vm-tg", if on { "ON" } else { "OFF" }, if on { gpui::rgb(0x7c3aed) } else { gpui::rgba(0xffffff1a) }, gpui::rgb(0xffffff))
                .on_click(move |_, _, cx| {
                    let next = { let mut h = phoenix_darkcord::host().write(); let n = !h.config().is_enabled("voiceMessages"); h.set_enabled("voiceMessages", n); let _ = h.save_config(); n };
                    e_tg.update(cx, |a, cx| { a.parity_toast(format!("Voice Messages: {}", if next { "ON" } else { "OFF" }), cx); cx.notify(); });
                })))
        .child(div().text_size(z(10.5)).text_color(gpui::rgb(0xa8a3b8)).child("Max Duration"))
        .child(div().flex().flex_wrap().gap(z(5.)).children(["30", "60", "120", "300"].into_iter().map(|m| {
            let sel = max_secs == m;
            let ec = e_m.clone();
            pill_btn(format!("dcp-vm-m-{m}"), format!("{m}s"), if sel { gpui::rgb(0x7c3aed) } else { gpui::rgba(0xffffff16) }, gpui::rgb(0xffffff))
                .on_click(move |_, _, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    h.config_mut().set_value("voiceMessages", "maxSeconds", serde_json::json!(m));
                    let _ = h.save_config();
                    drop(h);
                    ec.update(cx, |_, cx| cx.notify());
                })
        })))
        .child(div().text_size(z(10.5)).text_color(gpui::rgb(0xa8a3b8)).child("Container Format"))
        .child(div().flex().flex_wrap().gap(z(5.)).children(["ogg", "opus", "wav", "mp3"].into_iter().map(|f| {
            let sel = fmt == f;
            let ec = e_f.clone();
            pill_btn(format!("dcp-vm-f-{f}"), f.to_uppercase(), if sel { gpui::rgb(0x7c3aed) } else { gpui::rgba(0xffffff16) }, gpui::rgb(0xffffff))
                .on_click(move |_, _, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    h.config_mut().set_value("voiceMessages", "format", serde_json::json!(f));
                    let _ = h.save_config();
                    drop(h);
                    ec.update(cx, |_, cx| cx.notify());
                })
        })));
    shell_card("dcp-vm", "Voice Messages", Some(fmt.to_uppercase()), 320., e_cl, body)
}

fn render_voice_dictation(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let (on, lang) = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        (c.is_enabled("voiceDictation"), c.get_str("voiceDictation", "language", "en-US"))
    };
    let e_cl = cx.entity();
    let e_tg = cx.entity();
    let e_l = cx.entity();
    let body = div().flex().flex_col().gap(z(8.))
        .child(div().flex().items_center().justify_between()
            .child(div().text_size(z(11.5)).text_color(gpui::rgb(0xf5f2ff)).child("Voice Dictation"))
            .child(pill_btn("dcp-vd-tg", if on { "ON" } else { "OFF" }, if on { gpui::rgb(0x7c3aed) } else { gpui::rgba(0xffffff1a) }, gpui::rgb(0xffffff))
                .on_click(move |_, _, cx| {
                    let next = { let mut h = phoenix_darkcord::host().write(); let n = !h.config().is_enabled("voiceDictation"); h.set_enabled("voiceDictation", n); let _ = h.save_config(); n };
                    e_tg.update(cx, |a, cx| { a.parity_toast(format!("Voice Dictation: {}", if next { "ON" } else { "OFF" }), cx); cx.notify(); });
                })))
        .child(div().text_size(z(10.5)).text_color(gpui::rgb(0xa8a3b8)).child("Recognition Language"))
        .child(div().flex().flex_wrap().gap(z(5.)).children(["en-US", "fr-FR", "es-ES", "de-DE", "ar-SA"].into_iter().map(|l| {
            let sel = lang == l;
            let ec = e_l.clone();
            pill_btn(format!("dcp-vd-l-{l}"), l, if sel { gpui::rgb(0x7c3aed) } else { gpui::rgba(0xffffff16) }, gpui::rgb(0xffffff))
                .on_click(move |_, _, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    h.config_mut().set_value("voiceDictation", "language", serde_json::json!(l));
                    let _ = h.save_config();
                    drop(h);
                    ec.update(cx, |_, cx| cx.notify());
                })
        })));
    shell_card("dcp-vd", "Voice Dictation", Some(lang), 320., e_cl, body)
}

fn render_double_call(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let (on, auto_rejoin) = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        (c.is_enabled("doubleCall"), c.get_bool("doubleCall", "autoRejoin", false))
    };
    let e_cl = cx.entity();
    let e_tg = cx.entity();
    let e_ar = cx.entity();
    let body = div().flex().flex_col().gap(z(8.))
        .child(div().flex().items_center().justify_between()
            .child(div().text_size(z(11.5)).text_color(gpui::rgb(0xf5f2ff)).child("Double Call Mode"))
            .child(pill_btn("dcp-dc-tg", if on { "ON" } else { "OFF" }, if on { gpui::rgb(0x7c3aed) } else { gpui::rgba(0xffffff1a) }, gpui::rgb(0xffffff))
                .on_click(move |_, _, cx| {
                    let next = { let mut h = phoenix_darkcord::host().write(); let n = !h.config().is_enabled("doubleCall"); h.set_enabled("doubleCall", n); let _ = h.save_config(); n };
                    e_tg.update(cx, |a, cx| { a.parity_toast(format!("Double Call: {}", if next { "ON" } else { "OFF" }), cx); cx.notify(); });
                })))
        .child(div().flex().items_center().justify_between()
            .child(div().text_size(z(11.5)).text_color(gpui::rgb(0xf5f2ff)).child("Auto Rejoin Secondary"))
            .child(pill_btn("dcp-dc-ar", if auto_rejoin { "ON" } else { "OFF" }, if auto_rejoin { gpui::rgb(0x7c3aed) } else { gpui::rgba(0xffffff1a) }, gpui::rgb(0xffffff))
                .on_click(move |_, _, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    let next = !h.config().get_bool("doubleCall", "autoRejoin", false);
                    h.config_mut().set_value("doubleCall", "autoRejoin", serde_json::json!(next));
                    let _ = h.save_config();
                    drop(h);
                    e_ar.update(cx, |_, cx| cx.notify());
                })));
    shell_card("dcp-dc", "Double Call", None, 310., e_cl, body)
}

fn render_send_trail(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let entries = phoenix_darkcord::host().read().config().get_string_list("sendTrail", "entries");
    let e_cl = cx.entity();
    let e_clr = cx.entity();
    let mut list = div().id("dcp-strail-list").flex().flex_col().gap(z(4.)).max_h(z(200.)).overflow_y_scroll();
    if entries.is_empty() {
        list = list.child(div().p(z(8.)).text_size(z(11.)).text_color(gpui::rgb(0xa8a3b8)).child("No SendTrail entries logged yet."));
    } else {
        for (i, item) in entries.iter().rev().take(20).enumerate() {
            list = list.child(div().id(format!("dcp-strail-{i}")).px(z(8.)).py(z(5.)).rounded(z(8.)).bg(gpui::rgba(0xffffff10)).text_size(z(11.)).text_color(gpui::rgb(0xf5f2ff)).text_ellipsis().child(item.clone()));
        }
    }
    let body = div().flex().flex_col().gap(z(8.))
        .child(list)
        .child(div().flex().justify_end().child(
            pill_btn("dcp-strail-clr", "Clear Log", gpui::rgb(0xda373c), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                let mut h = phoenix_darkcord::host().write();
                h.config_mut().set_value("sendTrail", "entries", serde_json::json!(Vec::<String>::new()));
                let _ = h.save_config();
                drop(h);
                e_clr.update(cx, |a, cx| { a.parity_toast("Cleared SendTrail log.", cx); cx.notify(); });
            }),
        ));
    shell_card("dcp-strail", "SendTrail", Some(format!("{}", entries.len())), 350., e_cl, body)
}

fn render_detect_block(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let (on, notify, hits) = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        (c.is_enabled("detectBlock"), c.get_bool("detectBlock", "notifyOnBlock", true), c.get_string_list("detectBlock", "detectedIds"))
    };
    let e_cl = cx.entity();
    let e_tg = cx.entity();
    let e_nt = cx.entity();
    let body = div().flex().flex_col().gap(z(8.))
        .child(div().flex().items_center().justify_between()
            .child(div().text_size(z(11.5)).text_color(gpui::rgb(0xf5f2ff)).child("DetectBlock Active"))
            .child(pill_btn("dcp-db-tg", if on { "ON" } else { "OFF" }, if on { gpui::rgb(0x7c3aed) } else { gpui::rgba(0xffffff1a) }, gpui::rgb(0xffffff))
                .on_click(move |_, _, cx| {
                    let next = { let mut h = phoenix_darkcord::host().write(); let n = !h.config().is_enabled("detectBlock"); h.set_enabled("detectBlock", n); let _ = h.save_config(); n };
                    e_tg.update(cx, |a, cx| { a.parity_toast(format!("DetectBlock: {}", if next { "ON" } else { "OFF" }), cx); cx.notify(); });
                })))
        .child(div().flex().items_center().justify_between()
            .child(div().text_size(z(11.5)).text_color(gpui::rgb(0xf5f2ff)).child("Toast Notification"))
            .child(pill_btn("dcp-db-nt", if notify { "ON" } else { "OFF" }, if notify { gpui::rgb(0x7c3aed) } else { gpui::rgba(0xffffff1a) }, gpui::rgb(0xffffff))
                .on_click(move |_, _, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    let next = !h.config().get_bool("detectBlock", "notifyOnBlock", true);
                    h.config_mut().set_value("detectBlock", "notifyOnBlock", serde_json::json!(next));
                    let _ = h.save_config();
                    drop(h);
                    e_nt.update(cx, |_, cx| cx.notify());
                })))
        .child(div().text_size(z(10.5)).text_color(gpui::rgb(0xa8a3b8)).child(format!("Detected events: {}", hits.len())));
    shell_card("dcp-db", "DetectBlock", Some(format!("{}", hits.len())), 330., e_cl, body)
}

fn render_message_logger(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let (on, keep_del) = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        (c.is_enabled("messageLogger"), c.get_bool("messageLogger", "showDeletedInline", true))
    };
    let e_cl = cx.entity();
    let e_tg = cx.entity();
    let e_kd = cx.entity();
    let body = div().flex().flex_col().gap(z(8.))
        .child(div().flex().items_center().justify_between()
            .child(div().text_size(z(11.5)).text_color(gpui::rgb(0xf5f2ff)).child("MessageLogger"))
            .child(pill_btn("dcp-ml-tg", if on { "ON" } else { "OFF" }, if on { gpui::rgb(0x7c3aed) } else { gpui::rgba(0xffffff1a) }, gpui::rgb(0xffffff))
                .on_click(move |_, _, cx| {
                    let next = { let mut h = phoenix_darkcord::host().write(); let n = !h.config().is_enabled("messageLogger"); h.set_enabled("messageLogger", n); let _ = h.save_config(); n };
                    e_tg.update(cx, |a, cx| { a.parity_toast(format!("MessageLogger: {}", if next { "ON" } else { "OFF" }), cx); cx.notify(); });
                })))
        .child(div().flex().items_center().justify_between()
            .child(div().text_size(z(11.5)).text_color(gpui::rgb(0xf5f2ff)).child("Keep [DELETED] Inline"))
            .child(pill_btn("dcp-ml-kd", if keep_del { "ON" } else { "OFF" }, if keep_del { gpui::rgb(0x7c3aed) } else { gpui::rgba(0xffffff1a) }, gpui::rgb(0xffffff))
                .on_click(move |_, _, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    let next = !h.config().get_bool("messageLogger", "showDeletedInline", true);
                    h.config_mut().set_value("messageLogger", "showDeletedInline", serde_json::json!(next));
                    let _ = h.save_config();
                    drop(h);
                    e_kd.update(cx, |_, cx| cx.notify());
                })))
        .child(div().text_size(z(10.5)).text_color(gpui::rgb(0xa8a3b8)).child("Deleted messages stay visible in chat tagged with [DELETED] and are recorded to the plugin log."));
    shell_card("dcp-ml", "Message Logger", Some(if on { "ACTIVE".to_string() } else { "OFF".to_string() }), 340., e_cl, body)
}

fn render_lock_group(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let (on, auto_kick) = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        (c.is_enabled("lockGroup"), c.get_bool("lockGroup", "autoKick", false))
    };
    let e_cl = cx.entity();
    let e_tg = cx.entity();
    let e_ak = cx.entity();
    let body = div().flex().flex_col().gap(z(8.))
        .child(div().flex().items_center().justify_between()
            .child(div().text_size(z(11.5)).text_color(gpui::rgb(0xf5f2ff)).child("Lock Group DM"))
            .child(pill_btn("dcp-lg-tg", if on { "LOCKED" } else { "OPEN" }, if on { gpui::rgb(0x7c3aed) } else { gpui::rgba(0xffffff1a) }, gpui::rgb(0xffffff))
                .on_click(move |_, _, cx| {
                    let next = { let mut h = phoenix_darkcord::host().write(); let n = !h.config().is_enabled("lockGroup"); h.set_enabled("lockGroup", n); let _ = h.save_config(); n };
                    e_tg.update(cx, |a, cx| { a.parity_toast(format!("LockGroup: {}", if next { "LOCKED" } else { "OPEN" }), cx); cx.notify(); });
                })))
        .child(div().flex().items_center().justify_between()
            .child(div().text_size(z(11.5)).text_color(gpui::rgb(0xf5f2ff)).child("Warn on New Member"))
            .child(pill_btn("dcp-lg-ak", if auto_kick { "ON" } else { "OFF" }, if auto_kick { gpui::rgb(0x7c3aed) } else { gpui::rgba(0xffffff1a) }, gpui::rgb(0xffffff))
                .on_click(move |_, _, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    let next = !h.config().get_bool("lockGroup", "autoKick", false);
                    h.config_mut().set_value("lockGroup", "autoKick", serde_json::json!(next));
                    let _ = h.save_config();
                    drop(h);
                    e_ak.update(cx, |_, cx| cx.notify());
                })));
    shell_card("dcp-lg", "Lock Group", None, 320., e_cl, body)
}

fn render_cancel_friend_request(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let on = phoenix_darkcord::host().read().config().is_enabled("cancelFriendRequest");
    let e_cl = cx.entity();
    let e_tg = cx.entity();
    let body = div().flex().flex_col().gap(z(8.))
        .child(div().flex().items_center().justify_between()
            .child(div().text_size(z(11.5)).text_color(gpui::rgb(0xf5f2ff)).child("Cancel Friend Request"))
            .child(pill_btn("dcp-cfr-tg", if on { "ON" } else { "OFF" }, if on { gpui::rgb(0x7c3aed) } else { gpui::rgba(0xffffff1a) }, gpui::rgb(0xffffff))
                .on_click(move |_, _, cx| {
                    let next = { let mut h = phoenix_darkcord::host().write(); let n = !h.config().is_enabled("cancelFriendRequest"); h.set_enabled("cancelFriendRequest", n); let _ = h.save_config(); n };
                    e_tg.update(cx, |a, cx| { a.parity_toast(format!("cancelFriendRequest: {}", if next { "ON" } else { "OFF" }), cx); cx.notify(); });
                })))
        .child(div().text_size(z(10.5)).text_color(gpui::rgb(0xa8a3b8)).child("Adds quick cancel controls to outgoing friend requests and DM right-click menus."));
    shell_card("dcp-cfr", "Cancel Friend Request", None, 330., e_cl, body)
}

// =========================================================================
// Batch 4 — Client & Theme Plugins
// =========================================================================

fn render_compact_mode(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let (enabled, density) = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        (
            c.get_bool("compactMode", "enabled", false),
            c.get_str("compactMode", "density", "compact"),
        )
    };
    let e_cl = cx.entity();
    let e_tog = cx.entity();
    let modes = [("cozy", "Cozy"), ("compact", "Compact"), ("ultra", "Ultra")];
    let mut row = div().flex().flex_row().gap(z(6.));
    for (id, label) in modes {
        let e_m = cx.entity();
        let active = density == id;
        row = row.child(
            pill_btn(
                format!("dcp-cm-{id}"),
                label,
                if active { gpui::rgb(0x7c3aed) } else { gpui::rgba(0xffffff14) },
                gpui::rgb(0xffffff),
            )
            .on_click(move |_, _, cx| {
                let mut h = phoenix_darkcord::host().write();
                h.config_mut().set_value("compactMode", "density", serde_json::json!(id));
                let _ = h.save_config();
                drop(h);
                e_m.update(cx, |a, cx| a.parity_toast(format!("Compact density: {label}"), cx));
            }),
        );
    }
    let body = div()
        .flex()
        .flex_col()
        .gap(z(8.))
        .child(div().text_size(z(10.5)).text_color(gpui::rgb(0xb8b2c8)).child("Tighten sidebar spacing, message padding, and headers."))
        .child(row)
        .child(
            div().flex().justify_end().child(
                pill_btn(
                    "dcp-cm-tog",
                    if enabled { "Compact Mode: ON" } else { "Compact Mode: OFF" },
                    if enabled { gpui::rgb(0x23a55a) } else { gpui::rgba(0xffffff18) },
                    gpui::rgb(0xffffff),
                )
                .on_click(move |_, _, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    let next = !enabled;
                    h.config_mut().set_value("compactMode", "enabled", serde_json::json!(next));
                    let _ = h.save_config();
                    drop(h);
                    e_tog.update(cx, |a, cx| a.parity_toast(if next { "Compact Mode enabled." } else { "Compact Mode disabled." }, cx));
                }),
            ),
        );
    shell_card("dcp-cm", "Compact Mode", Some(if enabled { "ON".into() } else { "OFF".into() }), 340., e_cl, body)
}

fn render_create_theme(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let (name, accent, bg, css) = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        (
            c.get_str("createTheme", "themeName", "Darkcord Custom"),
            c.get_str("createTheme", "accentHex", "#7c3aed"),
            c.get_str("createTheme", "bgHex", "#0f0d16"),
            c.get_str("createTheme", "customCss", ""),
        )
    };
    let e_cl = cx.entity();
    let e_edit = cx.entity();
    let e_copy = cx.entity();
    let name_c = name.clone();
    let acc_c = accent.clone();
    let bg_c = bg.clone();
    let css_c = css.clone();
    let preview_css = format!(
        "/* {name} */\n:root {{\n  --dc-accent: {accent};\n  --dc-bg: {bg};\n}}\n{css}"
    );
    let body = div()
        .flex()
        .flex_col()
        .gap(z(8.))
        .child(
            div().p(z(8.)).rounded(z(8.)).bg(gpui::rgba(0xffffff0c)).flex().flex_col().gap(z(4.))
                .child(div().text_size(z(11.)).font_weight(FontWeight::SEMIBOLD).text_color(gpui::rgb(0xf5f2ff)).child(name))
                .child(div().text_size(z(10.)).text_color(gpui::rgb(0xb8b2c8)).child(format!("Accent: {accent}  ·  Background: {bg}")))
                .child(div().text_size(z(9.5)).text_color(gpui::rgb(0x8e88a3)).child(if css.is_empty() { "No extra CSS overrides yet.".to_string() } else { format!("{} chars custom CSS", css.len()) })),
        )
        .child(
            div().flex().justify_end().gap(z(6.))
                .child(pill_btn("dcp-ct-imp", "Import CSS", gpui::rgba(0xffffff1c), gpui::rgb(0xf5f2ff)).on_click({
                    let e_im = cx.entity();
                    move |_, _, cx| {
                        e_im.update(cx, |_a, cx| {
                            let rx = cx.prompt_for_paths(gpui::PathPromptOptions {
                                files: true,
                                directories: false,
                                multiple: false,
                                prompt: Some("Select Theme CSS file".into()),
                            });
                            cx.spawn(async move |this, cx| {
                                if let Ok(Ok(Some(paths))) = rx.await {
                                    if let Some(p) = paths.into_iter().next() {
                                        if let Ok(raw) = std::fs::read_to_string(&p) {
                                            let tname = p.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Imported Theme".into());
                                            {
                                                let mut h = phoenix_darkcord::host().write();
                                                h.config_mut().set_value("createTheme", "themeName", serde_json::json!(tname));
                                                h.config_mut().set_value("createTheme", "customCss", serde_json::json!(raw));
                                                let _ = h.save_config();
                                            }
                                            let _ = this.update(cx, |a, cx| {
                                                a.parity_toast("Imported theme CSS file!", cx);
                                                cx.notify();
                                            });
                                        }
                                    }
                                }
                            }).detach();
                        });
                    }
                }))
                .child(pill_btn("dcp-ct-edit", "Edit Theme", gpui::rgb(0x7c3aed), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                    let (n0, a0, b0, c0) = (name_c.clone(), acc_c.clone(), bg_c.clone(), css_c.clone());
                    e_edit.update(cx, |a, cx| {
                        let ent = cx.entity();
                        open_form(
                            a,
                            "Create Theme",
                            vec![
                                crate::ui::modals::Field::new("Theme Name".into(), "Darkcord Custom".into(), n0),
                                crate::ui::modals::Field::new("Accent Hex".into(), "#7c3aed".into(), a0),
                                crate::ui::modals::Field::new("Background Hex".into(), "#0f0d16".into(), b0),
                                crate::ui::modals::Field::new("Custom CSS".into(), ".app { }".into(), c0),
                            ],
                            "Save Theme",
                            move |a, vals, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                h.config_mut().set_value("createTheme", "themeName", serde_json::json!(vals.first().cloned().unwrap_or_default()));
                                h.config_mut().set_value("createTheme", "accentHex", serde_json::json!(vals.get(1).cloned().unwrap_or_else(|| "#7c3aed".into())));
                                h.config_mut().set_value("createTheme", "bgHex", serde_json::json!(vals.get(2).cloned().unwrap_or_else(|| "#0f0d16".into())));
                                h.config_mut().set_value("createTheme", "customCss", serde_json::json!(vals.get(3).cloned().unwrap_or_default()));
                                let _ = h.save_config();
                                drop(h);
                                a.parity_toast("Saved custom theme.", cx);
                            },
                            cx,
                        );
                    });
                }))
                .child(pill_btn("dcp-ct-copy", "Copy CSS", gpui::rgba(0xffffff16), gpui::rgb(0xf5f2ff)).on_click(move |_, _, cx| {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(preview_css.clone()));
                    e_copy.update(cx, |a, cx| a.parity_toast("Copied theme CSS to clipboard.", cx));
                })),
        );
    shell_card("dcp-ct", "Create Theme", Some("CSS".into()), 360., e_cl, body)
}

fn render_hypesquad_changer(app: &PhoenixApp, cx: &mut Context<PhoenixApp>) -> AnyElement {
    // Prefer real Discord public_flags bits (64=Bravery, 128=Brilliance, 256=Balance)
    let flags = app.me.flags;
    let current_id: u8 = if (flags & 64) != 0 {
        1
    } else if (flags & 128) != 0 {
        2
    } else if (flags & 256) != 0 {
        3
    } else {
        match phoenix_darkcord::host().read().config().get_str("hypeSquadChanger", "house", "none").as_str() {
            "bravery" => 1,
            "brilliance" => 2,
            "balance" => 3,
            _ => 0,
        }
    };
    let badge_lbl = match current_id {
        1 => "Bravery",
        2 => "Brilliance",
        3 => "Balance",
        _ => "None",
    };
    let e_cl = cx.entity();
    let houses: [(u8, &'static str, &'static str, &'static str, u32); 4] = [
        (1, "bravery", "Bravery", "💜", 0x9c84ef),
        (2, "brilliance", "Brilliance", "🧡", 0xf47b67),
        (3, "balance", "Balance", "💚", 0x45ddc0),
        (0, "none", "Leave House", "🚪", 0x6b7280),
    ];
    let mut grid = div().flex().flex_col().gap(z(6.));
    for (hid, key, label, icon_g, color) in houses {
        let active = current_id == hid;
        let e_h = cx.entity();
        grid = grid.child(
            div()
                .id(format!("dcp-hs-{key}"))
                .px(z(10.))
                .py(z(7.))
                .rounded(z(8.))
                .bg(if active { gpui::rgba((color << 8) | 0x44) } else { gpui::rgba(0xffffff0e) })
                .border_1()
                .border_color(if active { gpui::rgb(color) } else { gpui::rgba(0xffffff14) })
                .hover(|s| s.bg(gpui::rgba((color << 8) | 0x33)).border_color(gpui::rgb(color)))
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_between()
                .on_click(move |_, _, cx| {
                    e_h.update(cx, |a, cx| {
                        let fut = a.backend.set_hypesquad(hid);
                        a.parity_toast(format!("Updating HypeSquad to {label}..."), cx);
                        cx.spawn(async move |this, cx| {
                            let res = fut.await;
                            let _ = this.update(cx, |a, cx| {
                                match res {
                                    Ok(()) => {
                                        let cleared = a.me.flags & !(64 | 128 | 256);
                                        a.me.flags = match hid {
                                            1 => cleared | 64,
                                            2 => cleared | 128,
                                            3 => cleared | 256,
                                            _ => cleared,
                                        };
                                        {
                                            let mut h = phoenix_darkcord::host().write();
                                            h.config_mut().set_value("hypeSquadChanger", "house", serde_json::json!(key));
                                            let _ = h.save_config();
                                        }
                                        a.parity_toast(format!("HypeSquad updated: {label}!"), cx);
                                    }
                                    Err(e) => {
                                        a.parity_toast(format!("HypeSquad failed: {e}"), cx);
                                    }
                                }
                                cx.notify();
                            });
                        }).detach();
                    });
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(z(8.))
                        .child(div().text_size(z(14.)).child(icon_g))
                        .child(div().text_size(z(11.)).font_weight(FontWeight::SEMIBOLD).text_color(gpui::rgb(0xf5f2ff)).child(label)),
                )
                .child(div().text_size(z(9.5)).text_color(gpui::rgb(color)).child(if active { "Active" } else { "Select" })),
        );
    }
    shell_card("dcp-hs", "HypeSquad Changer", Some(badge_lbl.to_string()), 320., e_cl, grid)
}

fn render_icon_viewer(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let query = phoenix_darkcord::host()
        .read()
        .config()
        .get_str("iconViewer", "search", "");
    let e_cl = cx.entity();
    let e_search = cx.entity();
    let icons = [
        "shield", "star", "bell", "lock", "compass", "file", "mic", "headphones",
        "search", "settings", "home", "music", "video", "chat/copy", "check", "trash",
    ];
    let q_l = query.to_lowercase();
    let filtered: Vec<&str> = icons.iter().copied().filter(|ic| q_l.is_empty() || ic.contains(&q_l)).collect();
    let mut grid = div().id("dcp-iv-grid").flex().flex_wrap().gap(z(6.)).max_h(z(180.)).overflow_y_scroll();
    for ic in filtered.iter() {
        let ic_s = ic.to_string();
        let e_c = cx.entity();
        grid = grid.child(
            div()
                .id(format!("dcp-iv-{ic}"))
                .px(z(8.))
                .py(z(6.))
                .rounded(z(6.))
                .bg(gpui::rgba(0xffffff10))
                .cursor_pointer()
                .text_size(z(10.))
                .text_color(gpui::rgb(0xe9e4f5))
                .on_click(move |_, _, cx| {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(ic_s.clone()));
                    e_c.update(cx, |a, cx| a.parity_toast(format!("Copied icon name: {ic_s}"), cx));
                })
                .child(*ic),
        );
    }
    let q_init = query.clone();
    let body = div()
        .flex()
        .flex_col()
        .gap(z(8.))
        .child(
            div().flex().justify_between().items_center()
                .child(div().text_size(z(10.5)).text_color(gpui::rgb(0xb8b2c8)).child(format!("{} built-in icons", filtered.len())))
                .child(pill_btn("dcp-iv-f", if query.is_empty() { "Filter" } else { "Edit Filter" }, gpui::rgba(0xffffff16), gpui::rgb(0xf5f2ff)).on_click(move |_, _, cx| {
                    let init = q_init.clone();
                    e_search.update(cx, |a, cx| {
                        let ent = cx.entity();
                        open_form(
                            a,
                            "Filter Icons",
                            vec![crate::ui::modals::Field::new("Search".into(), "mic, bell, shield...".into(), init)],
                            "Filter",
                            move |a, vals, cx| {
                                let v = vals.first().cloned().unwrap_or_default();
                                let mut h = phoenix_darkcord::host().write();
                                h.config_mut().set_value("iconViewer", "search", serde_json::json!(v));
                                let _ = h.save_config();
                                drop(h);
                                cx.notify();
                            },
                            cx,
                        );
                    });
                })),
        )
        .child(grid);
    shell_card("dcp-iv", "Icon Viewer", Some(format!("{}", filtered.len())), 380., e_cl, body)
}

fn render_macos_buttons(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let (enabled, style) = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        (
            c.get_bool("macOsButtons", "enabled", false),
            c.get_str("macOsButtons", "style", "classic"),
        )
    };
    let e_cl = cx.entity();
    let e_tog = cx.entity();
    let e_s1 = cx.entity();
    let e_s2 = cx.entity();
    let body = div()
        .flex()
        .flex_col()
        .gap(z(8.))
        .child(
            div().flex().items_center().gap(z(8.)).p(z(10.)).rounded(z(8.)).bg(gpui::rgba(0xffffff0c))
                .child(div().w(z(12.)).h(z(12.)).rounded_full().bg(gpui::rgb(0xff5f57)))
                .child(div().w(z(12.)).h(z(12.)).rounded_full().bg(gpui::rgb(0xfebc2e)))
                .child(div().w(z(12.)).h(z(12.)).rounded_full().bg(gpui::rgb(0x28c840)))
                .child(div().pl(z(6.)).text_size(z(10.5)).text_color(gpui::rgb(0xd8d4e6)).child(format!("Preview ({style})"))),
        )
        .child(
            div().flex().gap(z(6.))
                .child(pill_btn("dcp-mac-c", "Classic", if style == "classic" { gpui::rgb(0x7c3aed) } else { gpui::rgba(0xffffff16) }, gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    h.config_mut().set_value("macOsButtons", "style", serde_json::json!("classic"));
                    let _ = h.save_config();
                    drop(h);
                    e_s1.update(cx, |_, cx| cx.notify());
                }))
                .child(pill_btn("dcp-mac-g", "Graphite", if style == "graphite" { gpui::rgb(0x7c3aed) } else { gpui::rgba(0xffffff16) }, gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    h.config_mut().set_value("macOsButtons", "style", serde_json::json!("graphite"));
                    let _ = h.save_config();
                    drop(h);
                    e_s2.update(cx, |_, cx| cx.notify());
                }))
                .child(pill_btn("dcp-mac-tog", if enabled { "ON" } else { "OFF" }, if enabled { gpui::rgb(0x23a55a) } else { gpui::rgba(0xffffff18) }, gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    h.config_mut().set_value("macOsButtons", "enabled", serde_json::json!(!enabled));
                    let _ = h.save_config();
                    drop(h);
                    e_tog.update(cx, |a, cx| a.parity_toast(if !enabled { "macOS titlebar buttons enabled." } else { "macOS titlebar buttons disabled." }, cx));
                })),
        );
    shell_card("dcp-mac", "macOS Buttons", Some(if enabled { "ON".into() } else { "OFF".into() }), 330., e_cl, body)
}

fn render_live_wallpaper(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let (enabled, url, opacity, blur) = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        (
            c.get_bool("liveWallpaper", "enabled", false),
            c.get_str("liveWallpaper", "mediaUrl", ""),
            c.get_str("liveWallpaper", "opacity", "0.35"),
            c.get_str("liveWallpaper", "blur", "4"),
        )
    };
    let e_cl = cx.entity();
    let e_edit = cx.entity();
    let e_tog = cx.entity();
    let (u0, o0, b0) = (url.clone(), opacity.clone(), blur.clone());
    let body = div()
        .flex()
        .flex_col()
        .gap(z(8.))
        .child(
            div().p(z(8.)).rounded(z(8.)).bg(gpui::rgba(0xffffff0c)).flex().flex_col().gap(z(4.))
                .child(div().text_size(z(10.5)).text_color(gpui::rgb(0xf5f2ff)).child(if url.is_empty() { "No wallpaper URL / path set".to_string() } else { url }))
                .child(div().text_size(z(9.5)).text_color(gpui::rgb(0x9e97b0)).child(format!("Opacity: {opacity}  ·  Blur: {blur}px"))),
        )
        .child(
            div().flex().justify_end().gap(z(6.))
                .child(pill_btn("dcp-lw-browse", "Browse", gpui::rgba(0xffffff1c), gpui::rgb(0xf5f2ff)).on_click({
                    let e_br = cx.entity();
                    move |_, _, cx| {
                        e_br.update(cx, |_a, cx| {
                            let rx = cx.prompt_for_paths(gpui::PathPromptOptions {
                                files: true,
                                directories: false,
                                multiple: false,
                                prompt: Some("Select Wallpaper Image / GIF / Video".into()),
                            });
                            cx.spawn(async move |this, cx| {
                                if let Ok(Ok(Some(paths))) = rx.await {
                                    if let Some(p) = paths.into_iter().next() {
                                        let s = p.to_string_lossy().to_string();
                                        {
                                            let mut h = phoenix_darkcord::host().write();
                                            h.config_mut().set_value("liveWallpaper", "mediaUrl", serde_json::json!(s));
                                            h.config_mut().set_value("liveWallpaper", "enabled", serde_json::json!(true));
                                            let _ = h.save_config();
                                        }
                                        let _ = this.update(cx, |a, cx| {
                                            a.parity_toast("Selected Live Wallpaper file!", cx);
                                            cx.notify();
                                        });
                                    }
                                }
                            }).detach();
                        });
                    }
                }))
                .child(pill_btn("dcp-lw-edit", "Set Media", gpui::rgb(0x7c3aed), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                    let (u1, o1, b1) = (u0.clone(), o0.clone(), b0.clone());
                    e_edit.update(cx, |a, cx| {
                        let ent = cx.entity();
                        open_form(
                            a,
                            "Live Wallpaper Settings",
                            vec![
                                crate::ui::modals::Field::new("Image / GIF / Video URL".into(), "https://... or file path".into(), u1),
                                crate::ui::modals::Field::new("Opacity (0.0 - 1.0)".into(), "0.35".into(), o1),
                                crate::ui::modals::Field::new("Blur (px)".into(), "4".into(), b1),
                            ],
                            "Save",
                            move |a, vals, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                h.config_mut().set_value("liveWallpaper", "mediaUrl", serde_json::json!(vals.first().cloned().unwrap_or_default()));
                                h.config_mut().set_value("liveWallpaper", "opacity", serde_json::json!(vals.get(1).cloned().unwrap_or_else(|| "0.35".into())));
                                h.config_mut().set_value("liveWallpaper", "blur", serde_json::json!(vals.get(2).cloned().unwrap_or_else(|| "4".into())));
                                let _ = h.save_config();
                                drop(h);
                                a.parity_toast("Saved Live Wallpaper settings.", cx);
                            },
                            cx,
                        );
                    });
                }))
                .child(pill_btn("dcp-lw-tog", if enabled { "Disable" } else { "Enable" }, if enabled { gpui::rgb(0xef4444) } else { gpui::rgb(0x23a55a) }, gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    h.config_mut().set_value("liveWallpaper", "enabled", serde_json::json!(!enabled));
                    let _ = h.save_config();
                    drop(h);
                    e_tog.update(cx, |a, cx| a.parity_toast(if !enabled { "Live Wallpaper enabled." } else { "Live Wallpaper disabled." }, cx));
                })),
        );
    shell_card("dcp-lw", "Live Wallpaper", Some(if enabled { "ACTIVE".into() } else { "OFF".into() }), 360., e_cl, body)
}

fn render_member_count(app: &PhoenixApp, cx: &mut Context<PhoenixApp>) -> AnyElement {
    let e_cl = cx.entity();
    let e_copy = cx.entity();
    let total_guilds = app.guilds.len();
    let total_users = app.users.len();
    let total_channels = app.channels.len();
    let active_vc_users: usize = app.channels.values().map(|c| c.voice_users.len()).sum();
    let active_g = app.sel.guild.and_then(|gid| app.guilds.iter().find(|g| g.id == gid));
    let (gname, gmem) = active_g
        .map(|g| (g.name.to_string(), g.member_count.unwrap_or(0)))
        .unwrap_or_else(|| ("Home / DMs".to_string(), 0));
    let summary = format!("{gname}: {gmem} members\nCached users: {total_users}\nGuilds: {total_guilds}\nIn voice: {active_vc_users}");
    let body = div()
        .flex()
        .flex_col()
        .gap(z(8.))
        .child(
            div().p(z(8.)).rounded(z(8.)).bg(gpui::rgba(0xffffff0c)).flex().flex_col().gap(z(4.))
                .child(div().text_size(z(11.5)).font_weight(FontWeight::SEMIBOLD).text_color(gpui::rgb(0xf5f2ff)).child(gname))
                .child(div().text_size(z(10.5)).text_color(gpui::rgb(0x4ade80)).child(format!("Members (reported): {gmem}")))
                .child(div().text_size(z(10.)).text_color(gpui::rgb(0xb8b2c8)).child(format!("Cached users: {total_users}  ·  Channels: {total_channels}  ·  In VC: {active_vc_users}"))),
        )
        .child(
            div().flex().justify_end().child(
                pill_btn("dcp-mc-copy", "Copy Counts", gpui::rgba(0xffffff16), gpui::rgb(0xf5f2ff)).on_click(move |_, _, cx| {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(summary.clone()));
                    e_copy.update(cx, |a, cx| a.parity_toast("Copied member count stats.", cx));
                }),
            ),
        );
    shell_card("dcp-mc", "Member Count", Some(format!("{gmem}")), 340., e_cl, body)
}

fn render_reset_the_server(app: &PhoenixApp, cx: &mut Context<PhoenixApp>) -> AnyElement {
    super::reset_the_server::render(app, cx)
}

fn render_server_cloner(app: &PhoenixApp, cx: &mut Context<PhoenixApp>) -> AnyElement {
    super::server_cloner::render(app, cx)
}

fn render_server_user_messager(app: &PhoenixApp, cx: &mut Context<PhoenixApp>) -> AnyElement {
    super::server_user_messager::render(app, cx)
}

// =========================================================================
// Batch 5 — Helpers & Misc Plugins
// =========================================================================

fn simple_toggle_card(
    id: &'static str,
    plugin_id: &'static str,
    title: &'static str,
    desc: &'static str,
    key: &'static str,
    default_on: bool,
    cx: &mut Context<PhoenixApp>,
) -> AnyElement {
    let enabled = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        if key == "enabled" {
            c.is_enabled(plugin_id)
        } else {
            c.get_bool(plugin_id, key, default_on)
        }
    };
    let e_cl = cx.entity();
    let e_tog = cx.entity();
    let body = div()
        .flex()
        .flex_col()
        .gap(z(8.))
        .child(div().text_size(z(10.5)).text_color(gpui::rgb(0xb8b2c8)).child(desc))
        .child(
            div().flex().justify_end().child(
                pill_btn(
                    format!("{id}-tog"),
                    if enabled { "Enabled" } else { "Disabled" },
                    if enabled { gpui::rgb(0x23a55a) } else { gpui::rgba(0xffffff18) },
                    gpui::rgb(0xffffff),
                )
                .on_click(move |_, _, cx| {
                    let next = !enabled;
                    let mut h = phoenix_darkcord::host().write();
                    if key == "enabled" {
                        h.set_enabled(plugin_id, next);
                    }
                    h.config_mut().set_value(plugin_id, key, serde_json::json!(next));
                    let _ = h.save_config();
                    drop(h);
                    e_tog.update(cx, |a, cx| {
                        a.parity_toast(format!("{title}: {}", if next { "ON" } else { "OFF" }), cx);
                        cx.notify();
                    });
                }),
            ),
        );
    shell_card(id, title, Some(if enabled { "ON".into() } else { "OFF".into() }), 340., e_cl, body)
}

fn render_darkcord_tutorial(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let step = phoenix_darkcord::host()
        .read()
        .config()
        .get_str("darkcordTutorial", "step", "0")
        .parse::<usize>()
        .unwrap_or(0)
        .min(3);
    let steps = [
        ("1. Dynamic Island Backpack", "Click the Backpack icon in the bottom-right dock to launch any plugin popout."),
        ("2. Voice & Screenshare", "Right-click any user in a VC or chat to Follow in VC, check Voice Sessions, or toggle soundshare."),
        ("3. Messaging & Logging", "MessageLogger keeps deleted messages visible inline tagged [DELETED]."),
        ("4. Themes & Helpers", "Use Create Theme, Compact Mode, Live Wallpaper, and Switcher accounts to customize Phoenix."),
    ];
    let (heading, copy) = steps[step];
    let e_cl = cx.entity();
    let e_prev = cx.entity();
    let e_next = cx.entity();
    let body = div()
        .flex()
        .flex_col()
        .gap(z(8.))
        .child(
            div().p(z(8.)).rounded(z(8.)).bg(gpui::rgba(0xffffff0c)).flex().flex_col().gap(z(4.))
                .child(div().text_size(z(11.)).font_weight(FontWeight::SEMIBOLD).text_color(gpui::rgb(0xf5f2ff)).child(heading))
                .child(div().text_size(z(10.5)).text_color(gpui::rgb(0xc8c2d8)).child(copy)),
        )
        .child(
            div().flex().justify_between().items_center()
                .child(pill_btn("dcp-tut-prev", "Back", gpui::rgba(0xffffff16), gpui::rgb(0xf5f2ff)).on_click(move |_, _, cx| {
                    let next = step.saturating_sub(1);
                    let mut h = phoenix_darkcord::host().write();
                    h.config_mut().set_value("darkcordTutorial", "step", serde_json::json!(next.to_string()));
                    let _ = h.save_config();
                    drop(h);
                    e_prev.update(cx, |_, cx| cx.notify());
                }))
                .child(div().text_size(z(9.5)).text_color(gpui::rgb(0x9e97b0)).child(format!("Step {} / {}", step + 1, steps.len())))
                .child(pill_btn("dcp-tut-next", if step + 1 == steps.len() { "Restart" } else { "Next" }, gpui::rgb(0x7c3aed), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                    let next = (step + 1) % steps.len();
                    let mut h = phoenix_darkcord::host().write();
                    h.config_mut().set_value("darkcordTutorial", "step", serde_json::json!(next.to_string()));
                    let _ = h.save_config();
                    drop(h);
                    e_next.update(cx, |_, cx| cx.notify());
                })),
        );
    shell_card("dcp-tut", "DARKCORD Tutorial", Some(format!("{}/{}", step + 1, steps.len())), 380., e_cl, body)
}

fn render_equicord_helper(cx: &mut Context<PhoenixApp>) -> AnyElement {
    simple_toggle_card(
        "dcp-eqh",
        "equicordHelper",
        "Equicord Helper",
        "Enables compatibility shims and quick-copy diagnostics for ported Equicord plugins.",
        "enabled",
        true,
        cx,
    )
}

fn render_double_emoji(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let (enabled, count) = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        (
            c.get_bool("doubleEmoji", "enabled", false),
            c.get_str("doubleEmoji", "repeatCount", "2"),
        )
    };
    let e_cl = cx.entity();
    let e_tog = cx.entity();
    let e_edit = cx.entity();
    let c0 = count.clone();
    let body = div()
        .flex()
        .flex_col()
        .gap(z(8.))
        .child(div().text_size(z(10.5)).text_color(gpui::rgb(0xb8b2c8)).child(format!("Automatically repeats sent emojis {count}×.")))
        .child(
            div().flex().justify_end().gap(z(6.))
                .child(pill_btn("dcp-de-cnt", "Set Count", gpui::rgba(0xffffff16), gpui::rgb(0xf5f2ff)).on_click(move |_, _, cx| {
                    let init = c0.clone();
                    e_edit.update(cx, |a, cx| {
                        let ent = cx.entity();
                        open_form(
                            a,
                            "Double Emoji Count",
                            vec![crate::ui::modals::Field::new("Repeat Count (2-5)".into(), "2".into(), init)],
                            "Save",
                            move |a, vals, cx| {
                                let v = vals.first().and_then(|x| x.trim().parse::<u32>().ok()).unwrap_or(2).clamp(2, 5);
                                let mut h = phoenix_darkcord::host().write();
                                h.config_mut().set_value("doubleEmoji", "repeatCount", serde_json::json!(v.to_string()));
                                let _ = h.save_config();
                                drop(h);
                                a.parity_toast(format!("Emoji repeat set to {v}×."), cx);
                            },
                            cx,
                        );
                    });
                }))
                .child(pill_btn("dcp-de-tog", if enabled { "ON" } else { "OFF" }, if enabled { gpui::rgb(0x23a55a) } else { gpui::rgba(0xffffff18) }, gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                    let next = !enabled;
                    let mut h = phoenix_darkcord::host().write();
                    h.set_enabled("doubleEmoji", next);
                    h.config_mut().set_value("doubleEmoji", "enabled", serde_json::json!(next));
                    let _ = h.save_config();
                    drop(h);
                    e_tog.update(cx, |a, cx| {
                        a.parity_toast(if next { "Double Emoji enabled." } else { "Double Emoji disabled." }, cx);
                        cx.notify();
                    });
                })),
        );
    shell_card("dcp-de", "Double Emoji", Some(format!("{count}x")), 340., e_cl, body)
}

fn render_ghost_client(cx: &mut Context<PhoenixApp>) -> AnyElement {
    simple_toggle_card(
        "dcp-gc",
        "ghostClient",
        "Ghost Client",
        "Suppresses local read receipts and optional presence leaks while keeping normal chat functional.",
        "enabled",
        false,
        cx,
    )
}

fn render_fake_perm(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let (enabled, perms) = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        (
            c.is_enabled("fakePerm"),
            c.get_str("fakePerm", "perms", "ADMINISTRATOR"),
        )
    };
    let e_cl = cx.entity();
    let e_tog = cx.entity();
    let e_edit = cx.entity();
    let p0 = perms.clone();
    let body = div()
        .flex()
        .flex_col()
        .gap(z(8.))
        .child(div().text_size(z(10.5)).text_color(gpui::rgb(0xb8b2c8)).child("Client-side only UI permission preview (does not grant server perms)."))
        .child(div().p(z(6.)).rounded(z(6.)).bg(gpui::rgba(0xffffff0c)).text_size(z(10.)).text_color(gpui::rgb(0xe9e4f5)).child(perms))
        .child(
            div().flex().justify_end().gap(z(6.))
                .child(pill_btn("dcp-fp-ed", "Edit Flags", gpui::rgba(0xffffff16), gpui::rgb(0xf5f2ff)).on_click(move |_, _, cx| {
                    let init = p0.clone();
                    e_edit.update(cx, |a, cx| {
                        let ent = cx.entity();
                        open_form(
                            a,
                            "Fake Permission Flags",
                            vec![crate::ui::modals::Field::new("Flags".into(), "ADMINISTRATOR, MANAGE_CHANNELS".into(), init)],
                            "Save",
                            move |a, vals, cx| {
                                let v = vals.first().cloned().unwrap_or_default();
                                let mut h = phoenix_darkcord::host().write();
                                h.config_mut().set_value("fakePerm", "perms", serde_json::json!(v));
                                let _ = h.save_config();
                                drop(h);
                                a.parity_toast("Saved fake permission preview flags.", cx);
                            },
                            cx,
                        );
                    });
                }))
                .child(pill_btn("dcp-fp-tog", if enabled { "ON" } else { "OFF" }, if enabled { gpui::rgb(0x23a55a) } else { gpui::rgba(0xffffff18) }, gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                    let next = !enabled;
                    let mut h = phoenix_darkcord::host().write();
                    h.set_enabled("fakePerm", next);
                    h.config_mut().set_value("fakePerm", "enabled", serde_json::json!(next));
                    let _ = h.save_config();
                    drop(h);
                    e_tog.update(cx, |a, cx| {
                        a.parity_toast(if next { "FakePerm enabled." } else { "FakePerm disabled." }, cx);
                        cx.notify();
                    });
                })),
        );
    shell_card("dcp-fp", "FakePerm", Some(if enabled { "ON".into() } else { "OFF".into() }), 360., e_cl, body)
}

fn render_fast_discord(cx: &mut Context<PhoenixApp>) -> AnyElement {
    simple_toggle_card(
        "dcp-fd",
        "fastDiscord",
        "Fast Discord",
        "Reduces animations, background polling, and decorative blur effects for snappier frame times.",
        "enabled",
        true,
        cx,
    )
}

fn render_nsfw_gate_bypass(cx: &mut Context<PhoenixApp>) -> AnyElement {
    simple_toggle_card(
        "dcp-nsfw",
        "nsfwGateBypass",
        "NSFW Gate Bypass",
        "Toggles the client-side age-restricted channel warning overlay preference.",
        "enabled",
        false,
        cx,
    )
}

fn render_optimisations(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let (reduce_motion, lazy_images, trim_cache) = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        (
            c.get_bool("optimisations", "reduceMotion", true),
            c.get_bool("optimisations", "lazyImages", true),
            c.get_bool("optimisations", "trimCache", false),
        )
    };
    let e_cl = cx.entity();
    let e_rm = cx.entity();
    let e_li = cx.entity();
    let e_tc = cx.entity();
    let body = div()
        .flex()
        .flex_col()
        .gap(z(6.))
        .child(
            div().flex().justify_between().items_center().px(z(8.)).py(z(5.)).rounded(z(6.)).bg(gpui::rgba(0xffffff0c))
                .child(div().text_size(z(10.5)).text_color(gpui::rgb(0xe9e4f5)).child("Reduce motion"))
                .child(pill_btn("dcp-opt-rm", if reduce_motion { "ON" } else { "OFF" }, if reduce_motion { gpui::rgb(0x23a55a) } else { gpui::rgba(0xffffff18) }, gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    h.config_mut().set_value("optimisations", "reduceMotion", serde_json::json!(!reduce_motion));
                    let _ = h.save_config();
                    drop(h);
                    e_rm.update(cx, |_, cx| cx.notify());
                })),
        )
        .child(
            div().flex().justify_between().items_center().px(z(8.)).py(z(5.)).rounded(z(6.)).bg(gpui::rgba(0xffffff0c))
                .child(div().text_size(z(10.5)).text_color(gpui::rgb(0xe9e4f5)).child("Lazy-load images"))
                .child(pill_btn("dcp-opt-li", if lazy_images { "ON" } else { "OFF" }, if lazy_images { gpui::rgb(0x23a55a) } else { gpui::rgba(0xffffff18) }, gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    h.config_mut().set_value("optimisations", "lazyImages", serde_json::json!(!lazy_images));
                    let _ = h.save_config();
                    drop(h);
                    e_li.update(cx, |_, cx| cx.notify());
                })),
        )
        .child(
            div().flex().justify_between().items_center().px(z(8.)).py(z(5.)).rounded(z(6.)).bg(gpui::rgba(0xffffff0c))
                .child(div().text_size(z(10.5)).text_color(gpui::rgb(0xe9e4f5)).child("Aggressive cache trim"))
                .child(pill_btn("dcp-opt-tc", if trim_cache { "ON" } else { "OFF" }, if trim_cache { gpui::rgb(0x23a55a) } else { gpui::rgba(0xffffff18) }, gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    h.config_mut().set_value("optimisations", "trimCache", serde_json::json!(!trim_cache));
                    let _ = h.save_config();
                    drop(h);
                    e_tc.update(cx, |_, cx| cx.notify());
                })),
        );
    shell_card("dcp-opt", "Optimisations", Some("PERF".into()), 350., e_cl, body)
}

fn render_qx_chat(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let (enabled, endpoint) = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        (
            c.get_bool("qxChat", "enabled", false),
            c.get_str("qxChat", "room", "lobby"),
        )
    };
    let e_cl = cx.entity();
    let e_edit = cx.entity();
    let e_tog = cx.entity();
    let r0 = endpoint.clone();
    let body = div()
        .flex()
        .flex_col()
        .gap(z(8.))
        .child(div().text_size(z(10.5)).text_color(gpui::rgb(0xb8b2c8)).child(format!("Current QX Chat room: #{endpoint}")))
        .child(
            div().flex().justify_end().gap(z(6.))
                .child(pill_btn("dcp-qx-rm", "Set Room", gpui::rgba(0xffffff16), gpui::rgb(0xf5f2ff)).on_click(move |_, _, cx| {
                    let init = r0.clone();
                    e_edit.update(cx, |a, cx| {
                        let ent = cx.entity();
                        open_form(
                            a,
                            "QX Chat Room",
                            vec![crate::ui::modals::Field::new("Room Name".into(), "lobby".into(), init)],
                            "Save",
                            move |a, vals, cx| {
                                let v = vals.first().cloned().unwrap_or_else(|| "lobby".into());
                                let mut h = phoenix_darkcord::host().write();
                                h.config_mut().set_value("qxChat", "room", serde_json::json!(v));
                                let _ = h.save_config();
                                drop(h);
                                a.parity_toast(format!("QX Chat room set to #{v}."), cx);
                            },
                            cx,
                        );
                    });
                }))
                .child(pill_btn("dcp-qx-tog", if enabled { "ON" } else { "OFF" }, if enabled { gpui::rgb(0x23a55a) } else { gpui::rgba(0xffffff18) }, gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    h.config_mut().set_value("qxChat", "enabled", serde_json::json!(!enabled));
                    let _ = h.save_config();
                    drop(h);
                    e_tog.update(cx, |a, cx| a.parity_toast(if !enabled { "QX Chat enabled." } else { "QX Chat disabled." }, cx));
                })),
        );
    shell_card("dcp-qx", "QX Chat", Some(endpoint), 340., e_cl, body)
}

fn render_show_hidden_channels(cx: &mut Context<PhoenixApp>) -> AnyElement {
    simple_toggle_card(
        "dcp-shc",
        "showHiddenChannels",
        "Show Hidden Channels",
        "Lists restricted channels from guild metadata with a locked indicator (messages remain inaccessible).",
        "enabled",
        true,
        cx,
    )
}

fn render_smooth_type(cx: &mut Context<PhoenixApp>) -> AnyElement {
    let (enabled, speed) = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        (
            c.is_enabled("SmoothType"),
            c.get_str("SmoothType", "speedMs", "120"),
        )
    };
    let e_cl = cx.entity();
    let e_edit = cx.entity();
    let e_tog = cx.entity();
    let sp0 = speed.clone();
    let body = div()
        .flex()
        .flex_col()
        .gap(z(8.))
        .child(div().text_size(z(10.5)).text_color(gpui::rgb(0xb8b2c8)).child(format!("Smooth composer caret glide: {speed}ms")))
        .child(
            div().flex().justify_end().gap(z(6.))
                .child(pill_btn("dcp-st-sp", "Set Speed", gpui::rgba(0xffffff16), gpui::rgb(0xf5f2ff)).on_click(move |_, _, cx| {
                    let init = sp0.clone();
                    e_edit.update(cx, |a, cx| {
                        let ent = cx.entity();
                        open_form(
                            a,
                            "SmoothType Speed",
                            vec![crate::ui::modals::Field::new("Duration (ms)".into(), "120".into(), init)],
                            "Save",
                            move |a, vals, cx| {
                                let v = vals.first().and_then(|x| x.trim().parse::<u32>().ok()).unwrap_or(120).clamp(20, 400);
                                let mut h = phoenix_darkcord::host().write();
                                h.config_mut().set_value("SmoothType", "speedMs", serde_json::json!(v.to_string()));
                                let _ = h.save_config();
                                drop(h);
                                a.parity_toast(format!("SmoothType speed set to {v}ms."), cx);
                            },
                            cx,
                        );
                    });
                }))
                .child(pill_btn("dcp-st-tog", if enabled { "ON" } else { "OFF" }, if enabled { gpui::rgb(0x23a55a) } else { gpui::rgba(0xffffff18) }, gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                    let next = !enabled;
                    let mut h = phoenix_darkcord::host().write();
                    h.set_enabled("SmoothType", next);
                    h.config_mut().set_value("SmoothType", "enabled", serde_json::json!(next));
                    let _ = h.save_config();
                    drop(h);
                    e_tog.update(cx, |a, cx| {
                        a.parity_toast(if next { "SmoothType enabled." } else { "SmoothType disabled." }, cx);
                        cx.notify();
                    });
                })),
        );
    shell_card("dcp-st", "SmoothType", Some(format!("{speed}ms")), 340., e_cl, body)
}

pub fn render(app: &PhoenixApp, _window: &Window, cx: &mut Context<PhoenixApp>) -> Option<AnyElement> {
    if phoenix_darkcord::host().read().config().get_bool("stealthMode", "active", false) {
        return None;
    }
    let active = state().lock().ok().and_then(|st| st.active)?;
    let (card, is_bottom, is_left) = match active {
        Popout::Music => (render_music(cx), false, false),
        Popout::VoiceSessions => (render_voice_sessions(app, cx), false, false),
        Popout::FriendDm => (render_friend_dm(app, cx), false, false),
        Popout::AutoDm => (render_auto_dm(cx), true, false),
        Popout::Backpack => (render_backpack(cx), true, false),
        Popout::Extras => (render_extras(cx), true, true),
        Popout::AccountPanel => (render_account_panel(cx), true, true),
        Popout::CustomProfile => (render_custom_profile(app, cx), false, false),
        Popout::PrivateSearch => (render_private_search(cx), false, false),
        Popout::Toolbox => (render_toolbox(cx), false, false),
        Popout::VcSearch => (render_vc_search(app, cx), false, false),
        Popout::SoundPad => (render_soundpad(cx), false, false),
        Popout::EventLogs => (render_event_logs(cx), false, false),
        Popout::SharePerms => (render_share_perms(app, cx), false, false),
        Popout::WordBomb => (render_word_bomb(cx), false, false),
        Popout::ExportDm => (render_export_dm(app, cx), false, false),
        Popout::PasscodeLock => (render_passcode_lock(cx), false, false),
        Popout::PrevNames => (render_prev_names(cx), false, false),
        Popout::SaveThem => (render_save_them(cx), false, false),
        Popout::SecureBookmarks => (render_secure_bookmarks(cx), false, false),
        Popout::BulkFriendRemove => (render_bulk_friend_remove(app, cx), false, false),
        Popout::InRole => (render_in_role(app, cx), false, false),
        Popout::LoginWithToken => (render_login_with_token(cx), false, false),
        Popout::CustomStream => (render_custom_stream(cx), false, false),
        Popout::SpatialAudio => (render_spatial_audio(cx), false, false),
        Popout::VoiceMessages => (render_voice_messages(cx), false, false),
        Popout::VoiceDictation => (render_voice_dictation(cx), false, false),
        Popout::DoubleCall => (render_double_call(cx), false, false),
        Popout::SendTrail => (render_send_trail(cx), false, false),
        Popout::DetectBlock => (render_detect_block(cx), false, false),
        Popout::MessageLogger => (render_message_logger(cx), false, false),
        Popout::LockGroup => (render_lock_group(cx), false, false),
        Popout::CancelFriendRequest => (render_cancel_friend_request(cx), false, false),
        Popout::CompactMode => (render_compact_mode(cx), false, false),
        Popout::CreateTheme => (render_create_theme(cx), false, false),
        Popout::HypeSquadChanger => (render_hypesquad_changer(app, cx), false, false),
        Popout::IconViewer => (render_icon_viewer(cx), false, false),
        Popout::MacOsButtons => (render_macos_buttons(cx), false, false),
        Popout::LiveWallpaper => (render_live_wallpaper(cx), false, false),
        Popout::MemberCount => (render_member_count(app, cx), false, false),
        Popout::ResetTheServer => (render_reset_the_server(app, cx), false, false),
        Popout::ServerCloner => (render_server_cloner(app, cx), false, false),
        Popout::ServerUserMessager => (render_server_user_messager(app, cx), false, false),
        Popout::DarkcordTutorial => (render_darkcord_tutorial(cx), false, false),
        Popout::EquicordHelper => (render_equicord_helper(cx), false, false),
        Popout::DoubleEmoji => (render_double_emoji(cx), false, false),
        Popout::GhostClient => (render_ghost_client(cx), false, false),
        Popout::FakePerm => (render_fake_perm(cx), false, false),
        Popout::FastDiscord => (render_fast_discord(cx), false, false),
        Popout::NsfwGateBypass => (render_nsfw_gate_bypass(cx), false, false),
        Popout::Optimisations => (render_optimisations(cx), false, false),
        Popout::QxChat => (render_qx_chat(cx), false, false),
        Popout::ShowHiddenChannels => (render_show_hidden_channels(cx), false, false),
        Popout::SmoothType => (render_smooth_type(cx), false, false),
        Popout::FakeDm => (render_fake_dm(app, cx), false, false),
    };
    Some(
        div()
            .id("darkcord-popout-layer")
            .absolute()
            .when(!is_bottom, |d| d.top(z(46.)).right(z(16.)))
            .when(is_bottom && !is_left, |d| d.bottom(z(68.)).right(z(18.)))
            .when(is_bottom && is_left, |d| d.bottom(z(68.)).left(z(78.)))
            .child(card)
            .into_any_element(),
    )
}
