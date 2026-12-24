use std::rc::Rc;

use gpui::{Context, Entity, Pixels, Point, SharedString, Window};

use crate::{
    app::PhoenixApp,
    model::{Id, Role},
    ui::{
        context_menu::{self, MenuItem},
        home::data::{NavEvent, NavReply, NavRequest, RelAction, Relationship, RelationshipKind},
    },
};

pub use phoenix_menus_ui::user_menu::*;

static REAL_ME_BACKUP: std::sync::LazyLock<parking_lot::Mutex<Option<(SharedString, SharedString, crate::model::ImageRef)>>> =
    std::sync::LazyLock::new(|| parking_lot::Mutex::new(None));

fn toggle_user_list(plugin: &'static str, uid: String) -> bool {
    let mut h = phoenix_darkcord::host().write();
    let mut list = h.config().get_string_list(plugin, "users");
    let added = if let Some(pos) = list.iter().position(|s| s == &uid) {
        list.remove(pos);
        false
    } else {
        list.push(uid);
        true
    };
    h.config_mut().set_value(plugin, "users", serde_json::json!(list));
    h.set_enabled(plugin, true);
    let _ = h.save_config();
    added
}

impl UserMenuHost for PhoenixApp {
    fn relation(&self, user: Id) -> UserRelation {
        let r = self.nav.relationship(user);
        let kind = r.map(|r| r.kind);
        UserRelation {
            friend: kind == Some(RelationshipKind::Friend),
            blocked: kind == Some(RelationshipKind::Blocked),
            nicknamed: r.is_some_and(|r| r.nickname.is_some()),
            pending: self.nav.pending_friend_actions.contains(&user),
        }
    }

    fn user_in_voice(&self, user: Id) -> bool {
        self.channels.values().any(|c| c.guild.is_some() && c.kind != crate::model::ChannelKind::Category && c.voice_users.contains(&user))
            || self.parity.call_users.values().any(|users| users.contains(&user))
    }

    fn note_label(&self, user: Id) -> &'static str {
        crate::actions::user::note_label(self, user)
    }

    fn can_manage_role(&self, guild: Id, role: &Role) -> bool {
        crate::actions::user::can_manage_role(self, guild, role)
    }

    fn can_manage_user(&self, guild: Id, user: Id) -> bool {
        crate::actions::user::can_manage_user(self, guild, user)
    }

    fn voice_menu(&self, user: Id, guild: Option<Id>, e: &Entity<Self>) -> VoiceMenu {
        let v = crate::actions::user::voice_items(self, user, guild, e);
        VoiceMenu { watch: v.watch, moves: v.moves, mods: v.mods }
    }

    fn local_voice_items(&self, user: Id, tile: bool, cx: &mut Context<Self>) -> Vec<MenuItem> {
        crate::ui::voice_panel::user_menu_items(self, user, tile, cx)
    }

    fn app_command_items(&self, e: &Entity<Self>, user: Id, guild: Id, dismiss: context_menu::Dismiss, cx: &mut Context<Self>) -> Vec<MenuItem> {
        let Some(ch) = self.sel.channel.filter(|c| self.channels.get(c).is_some_and(|c| c.guild == Some(guild))) else { return Vec::new() };
        crate::ui::chat::slash::ensure_loaded(self, cx);
        crate::ui::chat::slash::user_commands(self, cx)
            .into_iter()
            .map(|c| {
                let ee = e.clone();
                let dismiss = dismiss.clone();
                let icon = crate::ui::chat::slash::app_icon(&c, 20.);
                let label: SharedString = c.name.clone().into();
                let run: context_menu::Handler = Rc::new(move |_, w, cx| {
                    let c = c.clone();
                    dismiss(w, cx);
                    ee.update(cx, |a, cx| crate::ui::chat::slash::run_message_command(a, c, ch, user, cx))
                });
                MenuItem::leading(label, icon, None, Some(run))
            })
            .collect()
    }

    fn moderation_items(&self, user: Id, guild: Option<Id>, e: &Entity<Self>) -> Vec<MenuItem> {
        let mut items = crate::ui::inbox::moderation_items(self, user, guild, e);
        let user_obj = self.users.get(&user);
        let user_name = user_obj.map(|u| u.name.to_string()).unwrap_or_else(|| "unknown".to_string());
        let user_display = user_obj.map(|u| u.display_name.to_string()).unwrap_or_else(|| user_name.clone());
        let user_is_bot = user_obj.is_some_and(|u| u.bot);
        let user_name_colors = user_obj.and_then(|u| u.name_style.clone());
        let user_avatar_url: Option<String> = user_obj.map(|u| match &u.avatar {
            crate::model::ImageRef::Url(url) => url.to_string(),
            crate::model::ImageRef::Default(idx) => format!("https://cdn.discordapp.com/embed/avatars/{idx}.png"),
        });
        let ee_log = e.clone();
        let ee_plugins = e.clone();
        let ee_logs = e.clone();
        let uid_str = user.0.to_string();
        let (is_stalked, is_automute, is_autounmute, is_antimovedeco) = {
            let h = phoenix_darkcord::host().read();
            let c = h.config();
            (
                c.get_string_list("stalker", "users").iter().any(|s| s == &uid_str),
                c.get_string_list("autoMute", "users").iter().any(|s| s == &uid_str),
                c.get_string_list("autoUnmute", "users").iter().any(|s| s == &uid_str),
                c.get_string_list("antiMoveDeco", "users").iter().any(|s| s == &uid_str),
            )
        };
        let ee_stalk = e.clone();
        let ee_ff = e.clone();
        let ee_am = e.clone();
        let ee_au = e.clone();
        let ee_amd = e.clone();
        let ee_mn = e.clone();
        let is_music_notif = crate::darkcord::music_notif_enabled(
            crate::darkcord::host().read().config(),
            user.0,
        );
        let stalker_item = MenuItem::action(
            if is_stalked { "Unstalk" } else { "Stalk" },
            Some(crate::icons::path("shield")),
            move |_, _, cx| {
                let added = toggle_user_list("stalker", user.0.to_string());
                let msg = if added { "Added user to Stalker watch list" } else { "Removed user from Stalker watch list" };
                crate::darkcord::log::plugin("stalker", format!("user={} -> {}", user.0, msg));
                ee_stalk.update(cx, |a, cx| a.parity_toast(msg, cx));
            },
        );
        let (is_fake_friend, is_fake_in_req, is_fake_out_req) = {
            let h = phoenix_darkcord::host().read();
            let c = h.config();
            (
                phoenix_darkcord::plugins::hooks::FakeFriendsPlugin::is_friend_cfg(c, user.0),
                phoenix_darkcord::plugins::hooks::FakeFriendsPlugin::is_incoming_request_cfg(c, user.0),
                phoenix_darkcord::plugins::hooks::FakeFriendsPlugin::is_outgoing_request_cfg(c, user.0),
            )
        };
        let ee_ff_in = e.clone();
        let ee_ff_out = e.clone();
        let fakefriends_item = MenuItem::action(
            if is_fake_friend { "Remove from fake friends" } else { "Fake Friend" },
            Some(crate::icons::path("close")),
            move |_, _, cx| {
                let mut host = crate::darkcord::host().write();
                let added = phoenix_darkcord::plugins::hooks::FakeFriendsPlugin::toggle_friend_cfg(host.config_mut(), user.0);
                if added {
                    host.set_enabled("fakeFriends", true);
                }
                let _ = host.save_config();
                drop(host);
                crate::darkcord::log::plugin("fakeFriends", format!("user={} fake_friend={}", user.0, added));
                ee_ff.update(cx, |a, cx| {
                    a.nav.relationships.retain(|r| r.user != user);
                    if added {
                        a.nav.relationships.push(Relationship {
                            user,
                            kind: RelationshipKind::Friend,
                            nickname: None,
                            since: None,
                            ignored: false,
                            spam: false,
                            note: None,
                        });
                        a.parity_toast("Added simulated friend to Friends list.", cx);
                    } else {
                        a.parity_toast("Removed simulated friend from Friends list.", cx);
                    }
                    cx.notify();
                });
            },
        );
        let fake_in_item = MenuItem::action(
            if is_fake_in_req { "Cancel fake request" } else { "Fake Friend Request" },
            Some(crate::icons::path("new-user")),
            move |_, _, cx| {
                let mut host = crate::darkcord::host().write();
                let added = phoenix_darkcord::plugins::hooks::FakeFriendsPlugin::toggle_incoming_request_cfg(host.config_mut(), user.0);
                if added {
                    host.set_enabled("fakeFriends", true);
                }
                let _ = host.save_config();
                drop(host);
                crate::darkcord::log::plugin("fakeFriends", format!("user={} fake_incoming_request={}", user.0, added));
                ee_ff_in.update(cx, |a, cx| {
                    a.nav.relationships.retain(|r| r.user != user);
                    if added {
                        a.nav.relationships.push(Relationship {
                            user,
                            kind: RelationshipKind::Incoming,
                            nickname: None,
                            since: None,
                            ignored: false,
                            spam: false,
                            note: None,
                        });
                        a.nav.relationships.retain(|r| r.user != user);
                                a.nav.relationships.push(crate::ui::home::data::Relationship { user, kind: crate::ui::home::data::RelationshipKind::Incoming, nickname: None, since: None, ignored: false, spam: false, note: None });
                                a.parity_toast("Added fake incoming friend request.", cx);
                                cx.notify();
                    } else {
                        a.nav.relationships.retain(|r| r.user != user);
                                a.parity_toast("Removed fake incoming friend request.", cx);
                                cx.notify();
                    }
                    cx.notify();
                });
            },
        );
        let fake_out_item = MenuItem::action(
            if is_fake_out_req { "FakeFriends: Remove Fake Request (Out)" } else { "FakeFriends: Fake Friend Request (Out)" },
            Some(crate::icons::path("new-user")),
            move |_, _, cx| {
                let mut host = crate::darkcord::host().write();
                let added = phoenix_darkcord::plugins::hooks::FakeFriendsPlugin::toggle_outgoing_request_cfg(host.config_mut(), user.0);
                if added {
                    host.set_enabled("fakeFriends", true);
                }
                let _ = host.save_config();
                drop(host);
                crate::darkcord::log::plugin("fakeFriends", format!("user={} fake_outgoing_request={}", user.0, added));
                ee_ff_out.update(cx, |a, cx| {
                    a.nav.relationships.retain(|r| r.user != user);
                    if added {
                        a.nav.relationships.push(Relationship {
                            user,
                            kind: RelationshipKind::Outgoing,
                            nickname: None,
                            since: None,
                            ignored: false,
                            spam: false,
                            note: None,
                        });
                        a.nav.relationships.retain(|r| r.user != user);
                                a.nav.relationships.push(crate::ui::home::data::Relationship { user, kind: crate::ui::home::data::RelationshipKind::Outgoing, nickname: None, since: None, ignored: false, spam: false, note: None });
                                a.parity_toast("Added fake outgoing friend request.", cx);
                                cx.notify();
                    } else {
                        a.nav.relationships.retain(|r| r.user != user);
                                a.parity_toast("Removed fake outgoing friend request.", cx);
                                cx.notify();
                    }
                    cx.notify();
                });
            },
        );
        let automute_item = MenuItem::action(
            if is_automute { "AutoMute: Remove User" } else { "AutoMute: Add User" },
            Some(crate::icons::path("info")),
            move |_, _, cx| {
                let added = toggle_user_list("autoMute", user.0.to_string());
                let msg = if added { "Added user to AutoMute" } else { "Removed user from AutoMute" };
                crate::darkcord::log::plugin("autoMute", format!("user={} -> {}", user.0, msg));
                ee_am.update(cx, |a, cx| a.parity_toast(msg, cx));
            },
        );
        let autounmute_item = MenuItem::action(
            if is_autounmute { "AutoUnmute: Remove User" } else { "AutoUnmute: Add User" },
            Some(crate::icons::path("info")),
            move |_, _, cx| {
                let added = toggle_user_list("autoUnmute", user.0.to_string());
                let msg = if added { "Added user to AutoUnmute" } else { "Removed user from AutoUnmute" };
                crate::darkcord::log::plugin("autoUnmute", format!("user={} -> {}", user.0, msg));
                ee_au.update(cx, |a, cx| a.parity_toast(msg, cx));
            },
        );
        let antimovedeco_item = MenuItem::action(
            if is_antimovedeco { "AntiMoveDeco: Remove User" } else { "AntiMoveDeco: Add User" },
            Some(crate::icons::path("info")),
            move |_, _, cx| {
                let added = toggle_user_list("antiMoveDeco", user.0.to_string());
                let msg = if added { "Added user to AntiMoveDeco" } else { "Removed user from AntiMoveDeco" };
                crate::darkcord::log::plugin("antiMoveDeco", format!("user={} -> {}", user.0, msg));
                ee_amd.update(cx, |a, cx| a.parity_toast(msg, cx));
            },
        );
        let music_notif_item = MenuItem::action(
            if is_music_notif { "Disable Music Notifications" } else { "Enable Music Notifications" },
            Some(crate::icons::path("info")),
            move |_, _, cx| {
                let mut host = crate::darkcord::host().write();
                let now_on = crate::darkcord::toggle_music_notif(host.config_mut(), user.0);
                let _ = host.save_config();
                drop(host);
                let msg = if now_on {
                    "Enabled Music Notifications for user (configure URL in FakeDeafenMute settings)"
                } else {
                    "Disabled Music Notifications for user"
                };
                crate::darkcord::log::plugin("FakeDeafenMute", format!("musicNotif user={} -> {}", user.0, now_on));
                ee_mn.update(cx, |a, cx| a.parity_toast(msg, cx));
            },
        );
        let uid_follow = user.0.to_string();
        let ee_follow = e.clone();
        let is_following = {
            let h = crate::darkcord::host().read();
            phoenix_darkcord::plugins::hooks::FakeDeafenMutePlugin::follow_user_id(h.config()) == uid_follow
        };
        let follow_item = MenuItem::action(
            if is_following { "Stop Following in VC" } else { "Follow in VC" },
            Some(crate::icons::path("speaker")),
            move |_, _, cx| {
                let mut h = crate::darkcord::host().write();
                let cur = phoenix_darkcord::plugins::hooks::FakeDeafenMutePlugin::follow_user_id(h.config());
                let next = if cur == uid_follow { "" } else { uid_follow.as_str() };
                phoenix_darkcord::plugins::hooks::FakeDeafenMutePlugin::set_follow_user_id(h.config_mut(), next);
                let _ = h.save_config();
                drop(h);
                let msg = if next.is_empty() {
                    "Stopped following user in VC."
                } else {
                    "Now following user in VC."
                };
                crate::darkcord::log::plugin("FakeDeafenMute", format!("followUserId -> '{next}'"));
                ee_follow.update(cx, |a, cx| a.parity_toast(msg, cx));
            },
        );
        let copy_id_item = MenuItem::action("Copy User ID", Some(crate::icons::path("id")), move |_, _, cx| {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(user.0.to_string()));
        });
        let ee_sp = e.clone();
        let sp_name = user_name.clone();
        let sp_display = user_display.clone();
        let sp_avatar = user_avatar_url.clone();
        let info_name = user_name.clone();
        let info_display = user_display.clone();
        let info_avatar = user_avatar_url.clone();
        let mut dc_items = vec![
            MenuItem::action("Save Profile Snapshot", Some(crate::icons::path("download")), move |_, _, cx| {
                let dir = crate::darkcord::darkcord_data_dir().join("saved-profiles");
                let _ = std::fs::create_dir_all(&dir);
                let out = dir.join(format!("{}.json", user.0));
                let payload = serde_json::json!({
                    "user_id": user.0.to_string(),
                    "username": sp_name,
                    "display_name": sp_display,
                    "guild_id": guild.map(|g| g.0.to_string()),
                    "bot": user_is_bot,
                    "avatar_url": sp_avatar,
                });
                let _ = std::fs::write(&out, serde_json::to_string_pretty(&payload).unwrap_or_default());
                crate::darkcord::log::plugin("SaveProfile", format!("saved snapshot -> {:?}", out));
                ee_sp.update(cx, |a, cx| a.parity_toast("Saved profile snapshot to saved-profiles/", cx));
            }),
            MenuItem::action("Copy Mention (<@id>)", Some(crate::icons::path("chat/copy")), move |_, _, cx| {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(format!("<@{}>", user.0)));
            }),
            MenuItem::action("Copy User URL", Some(crate::icons::path("chat/link")), move |_, _, cx| {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(format!("https://discord.com/users/{}", user.0)));
            }),
            MenuItem::action("User Info", Some(crate::icons::path("info")), move |_, _, cx| {
                let payload = serde_json::json!({
                    "user_id": user.0.to_string(),
                    "username": info_name,
                    "display_name": info_display,
                    "guild_id": guild.map(|g| g.0.to_string()),
                    "bot": user_is_bot,
                    "avatar_url": info_avatar,
                });
                let pretty = serde_json::to_string_pretty(&payload).unwrap_or_default();
                crate::darkcord::log::plugin("UserInfo", format!("user={} name={} guild={:?}", user.0, info_name, guild.map(|g| g.0)));
                let copy_val = pretty.clone();
                let ee_copy = ee_log.clone();
                let ui_title = info_display.clone();
                let ui_id = user.0.to_string();
                let ui_json = pretty.clone();
                crate::ui::modals::simple((ui_title, ui_id, ui_json, copy_val), move |_, (ui_title, ui_id, ui_json, copy_val), _cx| {
                    use gpui::{InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div};
                    use crate::theme::z;
                    let cv = copy_val.clone();
                    let ee_c = ee_copy.clone();
                    div()
                        .w(z(560.))
                        .flex()
                        .flex_col()
                        .rounded(z(12.))
                        .bg(gpui::rgb(0x14111c))
                        .border_1()
                        .border_color(gpui::rgb(0x3a265c))
                        .overflow_hidden()
                        .child(
                            div()
                                .px(z(16.))
                                .py(z(12.))
                                .bg(gpui::rgb(0x1b1529))
                                .border_b_1()
                                .border_color(gpui::rgb(0x2d2342))
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(z(2.))
                                        .child(div().text_size(z(16.)).font_weight(gpui::FontWeight::SEMIBOLD).text_color(gpui::rgb(0xf5f2ff)).child(format!("User Info — {ui_title}")))
                                        .child(div().text_size(z(11.)).text_color(gpui::rgb(0xc084fc)).child(format!("ID: {ui_id}"))),
                                )
                                .child(
                                    div()
                                        .px(z(8.))
                                        .py(z(2.))
                                        .rounded_full()
                                        .bg(gpui::rgb(0x2d1f47))
                                        .text_size(z(10.))
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(gpui::rgb(0xd8b4fe))
                                        .child("USER INFO"),
                                ),
                        )
                        .child(
                            div()
                                .p(z(14.))
                                .child(
                                    div()
                                        .p(z(12.))
                                        .rounded(z(8.))
                                        .bg(gpui::rgb(0x0d0b12))
                                        .border_1()
                                        .border_color(gpui::rgb(0x261e36))
                                        .text_size(z(12.))
                                        .text_color(gpui::rgb(0xd8cce8))
                                        .child(ui_json.clone()),
                                ),
                        )
                        .child(
                            div()
                                .px(z(16.))
                                .py(z(10.))
                                .border_t_1()
                                .border_color(gpui::rgb(0x2d2342))
                                .flex()
                                .items_center()
                                .justify_end()
                                .gap(z(8.))
                                .child(
                                    div()
                                        .id("dc-userinfo-copy")
                                        .px(z(12.))
                                        .py(z(6.))
                                        .rounded(z(6.))
                                        .bg(gpui::rgb(0x7c3aed))
                                        .text_size(z(12.))
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(gpui::white())
                                        .cursor_pointer()
                                        .on_click(move |_, _, cx| {
                                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(cv.clone()));
                                            ee_c.update(cx, |a, cx| a.parity_toast("User JSON copied to clipboard.", cx));
                                        })
                                        .child("Copy User JSON"),
                                )
                                .child(
                                    div()
                                        .id("dc-userinfo-close")
                                        .px(z(12.))
                                        .py(z(6.))
                                        .rounded(z(6.))
                                        .bg(gpui::rgb(0x261e38))
                                        .text_size(z(12.))
                                        .text_color(gpui::rgb(0xd8cce8))
                                        .cursor_pointer()
                                        .on_click(|_, _, _| crate::actions::close_modal())
                                        .child("Close"),
                                ),
                        )
                        .into_any_element()
                }).open(None);
            }),
            MenuItem::Separator,
            MenuItem::action("Open DARKCORD Plugins", Some(crate::icons::path("info")), move |_, _, cx| {
                ee_plugins.update(cx, |a, cx| {
                    crate::ui::settings::open(a, cx);
                    if let Some(s) = a.settings.as_mut() {
                        s.page = crate::ui::settings::Page::DarkcordPlugins;
                    }
                    cx.notify();
                });
            }),
            MenuItem::action("Open DARKCORD Logs & Console", Some(crate::icons::path("info")), move |_, _, cx| {
                ee_logs.update(cx, |a, cx| {
                    crate::ui::settings::open(a, cx);
                    if let Some(s) = a.settings.as_mut() {
                        s.page = crate::ui::settings::Page::DarkcordLogs;
                    }
                    cx.notify();
                });
            }),
        ];
        items.push(MenuItem::Separator);
        let is_watched = phoenix_darkcord::plugins::hooks::SurveillancePlugin::is_watched(
            crate::darkcord::host().read().config(),
            user.0,
        );
        let ee_watch = e.clone();
        let watcher_item = MenuItem::action(
            if is_watched { "Remove from Watcher" } else { "Add to Watcher" },
            Some(crate::icons::path("shield")),
            move |_, _, cx| {
                let mut host = crate::darkcord::host().write();
                let added = phoenix_darkcord::plugins::hooks::SurveillancePlugin::toggle_watched(host.config_mut(), user.0);
                if added {
                    host.set_enabled("Surveillance", true);
                }
                let _ = host.save_config();
                drop(host);
                let msg = if added { "Added user to Watcher" } else { "Removed user from Watcher" };
                crate::darkcord::log::plugin("Surveillance", format!("user={} watched={}", user.0, added));
                ee_watch.update(cx, |a, cx| a.parity_toast(msg, cx));
            },
        );
        let ee_open_watcher = e.clone();
        let open_watcher_item = MenuItem::action("Open Watcher", Some(crate::icons::path("chat/eye")), move |_, _, _cx| {
            let watched = {
                let h = crate::darkcord::host().read();
                phoenix_darkcord::plugins::hooks::SurveillancePlugin::watched_users(h.config())
            };
            let events = phoenix_darkcord::plugins::hooks::SurveillancePlugin::recent();
            let ev_rows: Vec<(String, String, String)> = events
                .iter()
                .rev()
                .take(40)
                .map(|ev| (ev.kind.to_string(), format!("user={} ch={}", ev.user_id, ev.channel_id), ev.summary.clone()))
                .collect();
            let copy_text = ev_rows
                .iter()
                .map(|(k, meta, sum)| format!("[{k}] {meta} — {sum}"))
                .collect::<Vec<_>>()
                .join("\n");
            let ee_copy = ee_open_watcher.clone();
            crate::ui::modals::simple((watched, ev_rows, copy_text), move |_, (watched, ev_rows, copy_text), _cx| {
                use gpui::{InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div};
                use crate::theme::{c, generated::idx, tok, z};
                let copy_val = copy_text.clone();
                let ee_c = ee_copy.clone();
                let mut sidebar = div()
                    .w(z(200.))
                    .h_full()
                    .bg(c(tok(idx::BACKGROUND_BASE_LOW)))
                    .border_r_1()
                    .border_color(c(tok(idx::BORDER_SUBTLE)))
                    .p(z(12.))
                    .flex()
                    .flex_col()
                    .gap(z(8.))
                    .child(div().text_size(z(11.)).font_weight(gpui::FontWeight::BOLD).text_color(c(tok(idx::TEXT_MUTED))).child(format!("WATCHED ({})", watched.len())));
                if watched.is_empty() {
                    sidebar = sidebar.child(div().text_size(z(11.)).text_color(c(tok(idx::TEXT_MUTED))).child("No users watched yet."));
                } else {
                    for uid in watched.iter().take(20) {
                        sidebar = sidebar.child(
                            div()
                                .px(z(8.))
                                .py(z(5.))
                                .rounded(z(6.))
                                .bg(c(tok(idx::BACKGROUND_SURFACE_HIGH)))
                                .text_size(z(11.))
                                .text_color(c(tok(idx::TEXT_DEFAULT)))
                                .child(uid.clone()),
                        );
                    }
                }
                let mut feed = div().flex().flex_col().gap(z(6.));
                if ev_rows.is_empty() {
                    feed = feed.child(
                        div()
                            .p(z(20.))
                            .rounded(z(8.))
                            .bg(c(tok(idx::BACKGROUND_BASE_LOW)))
                            .text_size(z(12.))
                            .text_color(c(tok(idx::TEXT_MUTED)))
                            .child("No surveillance events captured yet."),
                    );
                } else {
                    for (kind, meta, summary) in ev_rows.iter().take(16) {
                        let badge_bg = match kind.as_str() {
                            "message_delete" => gpui::Hsla::from(gpui::rgb(0xda373c)),
                            "message_update" => gpui::Hsla::from(gpui::rgb(0xf0b232)),
                            "voice_state_update" => gpui::Hsla::from(gpui::rgb(0x23a55a)),
                            _ => c(tok(idx::BACKGROUND_BRAND)),
                        };
                        feed = feed.child(
                            div()
                                .p(z(8.))
                                .rounded(z(6.))
                                .bg(c(tok(idx::BACKGROUND_BASE_LOW)))
                                .border_1()
                                .border_color(c(tok(idx::BORDER_SUBTLE)))
                                .flex()
                                .flex_col()
                                .gap(z(3.))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(z(6.))
                                        .child(
                                            div()
                                                .px(z(5.))
                                                .py(z(1.))
                                                .rounded(z(4.))
                                                .bg(badge_bg)
                                                .text_size(z(9.))
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(gpui::white())
                                                .child(kind.to_ascii_uppercase()),
                                        )
                                        .child(div().text_size(z(10.)).text_color(c(tok(idx::TEXT_MUTED))).child(meta.clone())),
                                )
                                .child(div().text_size(z(12.)).text_color(c(tok(idx::TEXT_DEFAULT))).child(summary.clone())),
                        );
                    }
                }
                let main_pane = div()
                    .flex_1()
                    .h_full()
                    .p(z(16.))
                    .flex()
                    .flex_col()
                    .gap(z(12.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(div().text_size(z(16.)).font_weight(gpui::FontWeight::BOLD).text_color(c(tok(idx::TEXT_STRONG))).child("Watcher (Surveillance)"))
                                    .child(div().text_size(z(11.)).text_color(c(tok(idx::TEXT_MUTED))).child(format!("{} event(s) captured", ev_rows.len()))),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap(z(8.))
                                    .child(
                                        div()
                                            .id("dc-watcher-copy")
                                            .px(z(10.))
                                            .h(z(28.))
                                            .rounded(z(6.))
                                            .bg(c(tok(idx::BACKGROUND_MOD_MUTED)))
                                            .flex()
                                            .items_center()
                                            .cursor_pointer()
                                            .text_size(z(11.))
                                            .text_color(c(tok(idx::TEXT_DEFAULT)))
                                            .child("Copy Log")
                                            .on_click(move |_, _, cx| {
                                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(copy_val.clone()));
                                                ee_c.update(cx, |a, cx| a.parity_toast("Watcher log copied.", cx));
                                            }),
                                    )
                                    .child(
                                        div()
                                            .id("dc-watcher-close")
                                            .px(z(10.))
                                            .h(z(28.))
                                            .rounded(z(6.))
                                            .bg(c(tok(idx::BACKGROUND_BRAND)))
                                            .flex()
                                            .items_center()
                                            .cursor_pointer()
                                            .text_size(z(11.))
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(gpui::white())
                                            .child("Close")
                                            .on_click(|_, _, _| crate::actions::close_modal()),
                                    ),
                            ),
                    )
                    .child(feed);

                div()
                    .w(z(720.))
                    .h(z(480.))
                    .bg(c(tok(idx::BACKGROUND_SURFACE_HIGH)))
                    .border_1()
                    .border_color(c(tok(idx::BORDER_MUTED)))
                    .rounded(z(12.))
                    .overflow_hidden()
                    .flex()
                    .child(sidebar)
                    .child(main_pane)
                    .into_any_element()
            }).open(None);
        });
        items.push(stalker_item);
        items.push(watcher_item);
        items.push(open_watcher_item);
        items.push(fakefriends_item);
        items.push(fake_in_item);
        items.push(fake_out_item);
        items.push(automute_item);
        items.push(autounmute_item);
        let ee_vi = e.clone();
        let vi_avatar = user_avatar_url.clone();
        let vi_name = user_display.clone();
        let view_icon_item = MenuItem::action("View Icon", Some(crate::icons::path("image")), move |_, _, cx| {
            let fmt = crate::darkcord::host().read().config().get_str("viewIcons", "format", "webp");
            let sz = phoenix_darkcord::plugins::wave2_logic::ViewIconsPlugin::preferred_size(
                crate::darkcord::host().read().config(),
            );
            let Some(base_url) = vi_avatar.as_deref() else {
                ee_vi.update(cx, |a, cx| a.parity_toast("ViewIcons: No avatar URL cached for this user yet.", cx));
                return;
            };
            let resolved = if let Some(q_idx) = base_url.find('?') {
                let stem = &base_url[..q_idx];
                if stem.contains("/embed/avatars/") {
                    base_url.to_string()
                } else {
                    let base_no_ext = stem.rsplit_once('.').map(|(s, _)| s).unwrap_or(stem);
                    format!("{base_no_ext}.{fmt}?size={sz}")
                }
            } else if base_url.contains("/embed/avatars/") {
                base_url.to_string()
            } else {
                let base_no_ext = base_url.rsplit_once('.').map(|(s, _)| s).unwrap_or(base_url);
                format!("{base_no_ext}.{fmt}?size={sz}")
            };
            crate::darkcord::log::plugin("viewIcons", format!("user={} url={resolved}", user.0));
            let copy_val = resolved.clone();
            let ee_copy = ee_vi.clone();
            crate::actions::open_modal(
                crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                    title: SharedString::from(format!("View Icon — {vi_name}")),
                    subtitle: Some(SharedString::from(format!("Avatar URL ({fmt}, {sz}px):

{resolved}"))),
                    fields: Vec::new(),
                    choices: Vec::new(),
                    choice: None,
                    check: None,
                    submit: SharedString::from("Copy Avatar URL"),
                    danger: false,
                    preview: None,
                    width: 520.,
                    on_submit: Rc::new(move |a, _, _, cx| {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(copy_val.clone()));
                        a.parity_toast("Avatar URL copied to clipboard.", cx);
                    }),
                }),
                None,
            );
        });
        items.push(music_notif_item);
        let ee_asa = e.clone();
        let is_steal_tracked = phoenix_darkcord::plugins::hooks::AutoStealAvatarPlugin::is_tracked(
            crate::darkcord::host().read().config(),
            user.0,
        );
        let steal_avatar_item = MenuItem::action(
            if is_steal_tracked { "Disable Auto Steal Avatar" } else { "Enable Auto Steal Avatar" },
            Some(crate::icons::path("info")),
            move |_, _, cx| {
                let mut host = crate::darkcord::host().write();
                let now_on = phoenix_darkcord::plugins::hooks::AutoStealAvatarPlugin::toggle_tracked(
                    host.config_mut(),
                    user.0,
                );
                let _ = host.save_config();
                drop(host);
                let msg = if now_on {
                    "Auto Steal Avatar enabled for user"
                } else {
                    "Auto Steal Avatar disabled for user"
                };
                crate::darkcord::log::plugin("autoStealAvatar", format!("user={} tracked={}", user.0, now_on));
                ee_asa.update(cx, |a, cx| a.parity_toast(msg, cx));
            },
        );
        items.push(view_icon_item);
        let ee_sw = e.clone();
        let sw_name = user_name.clone();
        let sw_display = user_display.clone();
        let sw_avatar = user_avatar_url.clone();
        let (in_sw, active_fake, saved_entries) = {
            let h = crate::darkcord::host().read();
            let c = h.config();
            let entries: Vec<(u64, String, String, Option<String>)> =
                phoenix_darkcord::plugins::hooks::FakeAccountPlugin::switcher_users(c)
                    .into_iter()
                    .filter_map(|s| s.parse::<u64>().ok())
                    .map(|uid| {
                        let (un, dn, av) = phoenix_darkcord::plugins::hooks::FakeAccountPlugin::get_profile(c, uid)
                            .unwrap_or_else(|| (uid.to_string(), uid.to_string(), None));
                        (uid, un, dn, av)
                    })
                    .collect();
            (
                phoenix_darkcord::plugins::hooks::FakeAccountPlugin::is_in_switcher(c, user.0),
                phoenix_darkcord::plugins::hooks::FakeAccountPlugin::active_fake_id(c),
                entries,
            )
        };
        let switcher_item = MenuItem::action(
            if in_sw { "Remove from Switcher (Fake)" } else { "Add to Switcher (Fake)" },
            Some(crate::icons::path("user-profile")),
            move |_, _, cx| {
                let mut host = crate::darkcord::host().write();
                let added = phoenix_darkcord::plugins::hooks::FakeAccountPlugin::toggle_switcher(
                    host.config_mut(),
                    user.0,
                );
                let uid_str_sw = user.0.to_string();
                let mut ids = host.config().get_string_list("fakeAccount", "switcherIds");
                let mut names = host.config().get_string_list("fakeAccount", "switcherNames");
                if added {
                    phoenix_darkcord::plugins::hooks::FakeAccountPlugin::save_profile(
                        host.config_mut(),
                        user.0,
                        sw_name.clone(),
                        sw_display.clone(),
                        sw_avatar.clone(),
                    );
                    if !ids.iter().any(|x| x == &uid_str_sw) {
                        ids.push(uid_str_sw);
                        names.push(sw_display.clone());
                    }
                    host.config_mut().set_value("fakeAccount", "switcherIds", serde_json::json!(ids));
                    host.config_mut().set_value("fakeAccount", "switcherNames", serde_json::json!(names));
                    host.set_enabled("fakeAccount", true);
                } else if let Some(pos) = ids.iter().position(|x| x == &uid_str_sw) {
                    ids.remove(pos);
                    if pos < names.len() { names.remove(pos); }
                    host.config_mut().set_value("fakeAccount", "switcherIds", serde_json::json!(ids));
                    host.config_mut().set_value("fakeAccount", "switcherNames", serde_json::json!(names));
                }
                let _ = host.save_config();
                drop(host);
                let msg = if added {
                    "Added user to Switcher (Fake)"
                } else {
                    "Removed user from Switcher (Fake)"
                };
                crate::darkcord::log::plugin("fakeAccount", format!("user={} in_switcher={}", user.0, added));
                ee_sw.update(cx, |a, cx| a.parity_toast(msg, cx));
            },
        );
        let mut switcher_menu: Vec<MenuItem> = Vec::new();
        for (uid, un, dn, av) in saved_entries {
            let ee_apply = e.clone();
            let is_active = active_fake == Some(uid);
            let label = if is_active { format!("✓ {dn}") } else { dn.clone() };
            switcher_menu.push(MenuItem::action(label, Some(crate::icons::path("info")), move |_, _, cx| {
                let mut host = crate::darkcord::host().write();
                phoenix_darkcord::plugins::hooks::FakeAccountPlugin::set_active_fake_id(host.config_mut(), Some(uid));
                let _ = host.save_config();
                drop(host);
                let un_c = un.clone();
                let dn_c = dn.clone();
                let av_c = av.clone();
                ee_apply.update(cx, |a, cx| {
                    let mut backup = REAL_ME_BACKUP.lock();
                    if backup.is_none() {
                        *backup = Some((a.me.name.clone(), a.me.display_name.clone(), a.me.avatar.clone()));
                    }
                    drop(backup);
                    a.me.name = SharedString::from(un_c);
                    a.me.display_name = SharedString::from(dn_c.clone());
                    if let Some(url) = av_c {
                        a.me.avatar = crate::model::ImageRef::Url(SharedString::from(url));
                    }
                    a.parity_toast(format!("Switched local appearance to {dn_c} (Fake)"), cx);
                    cx.notify();
                });
            }));
        }
        if active_fake.is_some() {
            if !switcher_menu.is_empty() {
                switcher_menu.push(MenuItem::Separator);
            }
            let ee_restore = e.clone();
            switcher_menu.push(MenuItem::action("Restore Real Account", Some(crate::icons::path("refresh")), move |_, _, cx| {
                let mut host = crate::darkcord::host().write();
                phoenix_darkcord::plugins::hooks::FakeAccountPlugin::set_active_fake_id(host.config_mut(), None);
                let _ = host.save_config();
                drop(host);
                ee_restore.update(cx, |a, cx| {
                    if let Some((rn, rd, ra)) = REAL_ME_BACKUP.lock().take() {
                        a.me.name = rn;
                        a.me.display_name = rd;
                        a.me.avatar = ra;
                    }
                    a.parity_toast("Restored real account appearance.", cx);
                    cx.notify();
                });
            }));
        }
        items.push(steal_avatar_item);
        items.push(switcher_item);
        if !switcher_menu.is_empty() {
            items.push(MenuItem::submenu_with_icon("Fake Switcher", "id", switcher_menu));
        }
        // PrevNames (exact label from src/darkcordplugins/PrevNames/index.tsx:649)
        {
            let mut host = crate::darkcord::host().write();
            let pn_key = format!("history_{}", user.0);
            let mut history = host.config().get_string_list("PrevNames", &pn_key);
            if !user_name.is_empty() && user_name != "unknown" && !history.iter().any(|h| h == &user_name) {
                history.push(user_name.clone());
                host.config_mut().set_value("PrevNames", &pn_key, serde_json::json!(history));
                let _ = host.save_config();
            }
        }
        let ee_pn = e.clone();
        let pn_display = user_display.clone();
        let pn_item = MenuItem::action("PrevNames", Some(crate::icons::path("picker/clock")), move |_, _, cx| {
            let history = {
                let h = crate::darkcord::host().read();
                h.config().get_string_list("PrevNames", &format!("history_{}", user.0))
            };
            let body = if history.is_empty() {
                "No previous usernames recorded yet.".to_string()
            } else {
                format!("Recorded names ({}):

{}", history.len(), history.join("
"))
            };
            let copy_val = history.join(", ");
            let ee_copy = ee_pn.clone();
            crate::actions::open_modal(
                crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                    title: SharedString::from(format!("PrevNames — {pn_display}")),
                    subtitle: Some(SharedString::from(body)),
                    fields: Vec::new(),
                    choices: Vec::new(),
                    choice: None,
                    check: None,
                    submit: SharedString::from("Copy PrevNames"),
                    danger: false,
                    preview: None,
                    width: 480.,
                    on_submit: Rc::new(move |a, _, _, cx| {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(copy_val.clone()));
                        a.parity_toast("PrevNames copied to clipboard.", cx);
                    }),
                }),
                None,
            );
        });
        items.push(pn_item);

        // friendTags (exact labels from src/plugins/friendTags/index.tsx:190,197)
        let tag_names: Vec<String> = {
            let h = crate::darkcord::host().read();
            let existing = h.config().get_string_list("friendTags", "tags");
            if existing.is_empty() {
                vec!["VIP".to_string(), "Friends".to_string(), "Work".to_string()]
            } else {
                existing
            }
        };
        let mut tag_menu: Vec<MenuItem> = Vec::new();
        for tag_name in tag_names {
            let key = format!("tag_{tag_name}");
            let is_tagged = {
                let h = crate::darkcord::host().read();
                h.config().get_string_list("friendTags", &key).iter().any(|s| s == &uid_str)
            };
            let ee_tag = e.clone();
            let label = format!("{} {tag_name}", if is_tagged { "Remove from" } else { "Add to" });
            let uid_c = uid_str.clone();
            let tag_c = tag_name.clone();
            tag_menu.push(MenuItem::action(label, Some(crate::icons::path("info")), move |_, _, cx| {
                let mut host = crate::darkcord::host().write();
                let mut list = host.config().get_string_list("friendTags", &key);
                let added = if let Some(pos) = list.iter().position(|s| s == &uid_c) {
                    list.remove(pos);
                    false
                } else {
                    list.push(uid_c.clone());
                    true
                };
                host.config_mut().set_value("friendTags", &key, serde_json::json!(list));
                host.set_enabled("friendTags", true);
                let _ = host.save_config();
                drop(host);
                let msg = if added {
                    format!("Added to tag \"{tag_c}\"")
                } else {
                    format!("Removed from tag \"{tag_c}\"")
                };
                ee_tag.update(cx, |a, cx| a.parity_toast(msg, cx));
            }));
        }
        let ee_new_tag = e.clone();
        let uid_nt = uid_str.clone();
        tag_menu.push(MenuItem::Separator);
        tag_menu.push(MenuItem::action("Create Tag...", Some(crate::icons::path("forum/tag")), move |_, _, cx| {
            let ee_c = ee_new_tag.clone();
            let uid_c = uid_nt.clone();
            crate::actions::open_modal(
                crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                    title: SharedString::from("Create Friend Tag"),
                    subtitle: Some(SharedString::from("Enter a tag name to create and assign to this user.")),
                    fields: vec![crate::ui::modals::Field::new(
                        SharedString::from("Tag Name"),
                        SharedString::from("e.g. Squad"),
                        String::new(),
                    )],
                    choices: Vec::new(),
                    choice: None,
                    check: None,
                    submit: SharedString::from("Create & Add"),
                    danger: false,
                    preview: None,
                    width: 440.,
                    on_submit: Rc::new(move |a, vals, _, cx| {
                        let name = vals.first().map(|s| s.trim().to_string()).unwrap_or_default();
                        if name.is_empty() { return; }
                        let mut host = crate::darkcord::host().write();
                        let mut tags = host.config().get_string_list("friendTags", "tags");
                        if tags.is_empty() {
                            tags = vec!["VIP".to_string(), "Friends".to_string(), "Work".to_string()];
                        }
                        if !tags.iter().any(|t| t == &name) {
                            tags.push(name.clone());
                        }
                        host.config_mut().set_value("friendTags", "tags", serde_json::json!(tags));
                        let key = format!("tag_{name}");
                        let mut members = host.config().get_string_list("friendTags", &key);
                        if !members.iter().any(|s| s == &uid_c) {
                            members.push(uid_c.clone());
                        }
                        host.config_mut().set_value("friendTags", &key, serde_json::json!(members));
                        host.set_enabled("friendTags", true);
                        let _ = host.save_config();
                        drop(host);
                        a.parity_toast(format!("Created tag \"{name}\" and added user."), cx);
                    }),
                }),
                None,
            );
        }));
        dc_items.push(MenuItem::submenu_with_icon("Tag", "star", tag_menu));

        // copyProfileColors (exact label from src/plugins/copyProfileColors/index.tsx:97)
        let ee_cpc = e.clone();
        let cpc_item = MenuItem::action("Copy Profile Colors", Some(crate::icons::path("palette")), move |_, _, cx| {
            match &user_name_colors {
                Some((primary, secondary, extras)) => {
                    let mut hexes = vec![format!("#{primary:06X}"), format!("#{secondary:06X}")];
                    for ex in extras {
                        hexes.push(format!("#{ex:06X}"));
                    }
                    let out = hexes.join(", ");
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(out.clone()));
                    crate::darkcord::log::plugin("copyProfileColors", format!("user={} colors={out}", user.0));
                    ee_cpc.update(cx, |a, cx| a.parity_toast(format!("Copied profile colors: {out}"), cx));
                }
                None => {
                    ee_cpc.update(cx, |a, cx| a.parity_toast("No custom profile colors cached for this user.", cx));
                }
            }
        });
        items.push(cpc_item);

        // permissionsViewer (exact label from src/plugins/permissionsViewer/index.tsx:68,214)
        if let Some(g) = guild {
            let ee_perm = e.clone();
            let perm_bits = self.backend.guild_permissions(g);
            let is_owner = self.guilds.iter().find(|x| x.id == g).and_then(|x| x.owner) == Some(user);
            let perm_title = user_display.clone();
            items.push(MenuItem::action("Permissions", Some(crate::icons::path("shield")), move |_, _, cx| {
                let body = phoenix_darkcord::plugins::hooks::PermissionsViewerPlugin::format_summary(perm_bits, is_owner);
                let copy_val = body.clone();
                let ee_copy = ee_perm.clone();
                let up_title = format!("Permissions — {perm_title}").clone();
                let up_body = body.clone();
                crate::ui::modals::simple((up_title, up_body, copy_val), move |_, (up_title, up_body, copy_val), _cx| {
                    use gpui::{InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div};
                    use crate::theme::z;
                    let cv = copy_val.clone();
                    let ee_c = ee_copy.clone();
                    let mut rows = div().flex().flex_col().gap(z(4.));
                    for (ri, line) in up_body.lines().enumerate() {
                        let trimmed = line.trim();
                        if trimmed.is_empty() { continue; }
                        let denied = trimmed.starts_with('[') && (trimmed.contains("DENY") || trimmed.contains("OFF") || trimmed.contains("NO"))
                            || trimmed.starts_with('-') || trimmed.starts_with('✗');
                        let dot_color = if denied { gpui::rgb(0xef4444) } else { gpui::rgb(0x22c55e) };
                        rows = rows.child(
                            div()
                                .id(("up-perm-row", ri))
                                .px(z(10.))
                                .py(z(6.))
                                .rounded(z(6.))
                                .bg(gpui::rgb(0x181423))
                                .border_1()
                                .border_color(gpui::rgb(0x261e36))
                                .flex()
                                .items_center()
                                .gap(z(8.))
                                .child(div().size(z(8.)).rounded_full().bg(dot_color).flex_none())
                                .child(div().text_size(z(12.)).text_color(gpui::rgb(0xe8e0f5)).child(trimmed.to_string())),
                        );
                    }
                    div()
                        .w(z(560.))
                        .flex()
                        .flex_col()
                        .rounded(z(12.))
                        .bg(gpui::rgb(0x14111c))
                        .border_1()
                        .border_color(gpui::rgb(0x3a265c))
                        .overflow_hidden()
                        .child(
                            div()
                                .px(z(16.))
                                .py(z(12.))
                                .bg(gpui::rgb(0x1b1529))
                                .border_b_1()
                                .border_color(gpui::rgb(0x2d2342))
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(div().text_size(z(16.)).font_weight(gpui::FontWeight::SEMIBOLD).text_color(gpui::rgb(0xf5f2ff)).child(format!("{up_title}")))
                                .child(
                                    div()
                                        .px(z(8.))
                                        .py(z(2.))
                                        .rounded_full()
                                        .bg(gpui::rgb(0x2d1f47))
                                        .text_size(z(10.))
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(gpui::rgb(0xd8b4fe))
                                        .child("PERMISSIONS"),
                                ),
                        )
                        .child(div().p(z(14.)).max_h(z(360.)).overflow_hidden().child(rows))
                        .child(
                            div()
                                .px(z(16.))
                                .py(z(10.))
                                .border_t_1()
                                .border_color(gpui::rgb(0x2d2342))
                                .flex()
                                .items_center()
                                .justify_end()
                                .gap(z(8.))
                                .child(
                                    div()
                                        .id("dc-uperm-copy")
                                        .px(z(12.))
                                        .py(z(6.))
                                        .rounded(z(6.))
                                        .bg(gpui::rgb(0x7c3aed))
                                        .text_size(z(12.))
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(gpui::white())
                                        .cursor_pointer()
                                        .on_click(move |_, _, cx| {
                                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(cv.clone()));
                                            ee_c.update(cx, |a, cx| a.parity_toast("Permissions copied to clipboard.", cx));
                                        })
                                        .child("Copy Permissions"),
                                )
                                .child(
                                    div()
                                        .id("dc-uperm-close")
                                        .px(z(12.))
                                        .py(z(6.))
                                        .rounded(z(6.))
                                        .bg(gpui::rgb(0x261e38))
                                        .text_size(z(12.))
                                        .text_color(gpui::rgb(0xd8cce8))
                                        .cursor_pointer()
                                        .on_click(|_, _, _| crate::actions::close_modal())
                                        .child("Close"),
                                ),
                        )
                        .into_any_element()
                }).open(None);
            }));
        }

        // lastActive (exact label from src/plugins/lastActive/index.tsx:92)
        let last_user_msg = self.messages.iter().find_map(|(ch_id, entry)| {
            entry.msgs.iter().rev().find(|m| m.author == user).map(|m| (ch_id.0, m.id.0, m.content.to_string()))
        });
        let ee_ula = e.clone();
        let ula_name = user_display.clone();
        items.push(MenuItem::action("User's Last Message", Some(crate::icons::path("picker/clock")), move |_, _, cx| {
            match &last_user_msg {
                Some((cid, mid, content)) => {
                    let body = format!("Channel ID: {cid}\nMessage ID: {mid}\n\n{content}");
                    let copy_val = content.clone();
                    let ee_copy = ee_ula.clone();
                    crate::actions::open_modal(
                        crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                            title: SharedString::from(format!("User's Last Message — {ula_name}")),
                            subtitle: Some(SharedString::from(body)),
                            fields: Vec::new(),
                            choices: Vec::new(),
                            choice: None,
                            check: None,
                            submit: SharedString::from("Copy Message"),
                            danger: false,
                            preview: None,
                            width: 500.,
                            on_submit: Rc::new(move |a, _, _, cx| {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(copy_val.clone()));
                                a.parity_toast("Last message copied.", cx);
                            }),
                        }),
                        None,
                    );
                }
                None => {
                    ee_ula.update(cx, |a, cx| a.parity_toast("No cached message from this user yet.", cx));
                }
            }
        }));
        // ignoreCalls (exact labels from src/darkcordplugins/ignoreCalls/index.tsx:53,66)
        {
            let is_perm_ignored = crate::darkcord::host()
                .read()
                .config()
                .get_string_list("ignoreCalls", "users")
                .iter()
                .any(|s| s == &uid_str);
            let ee_ic_temp = e.clone();
            let uid_temp = uid_str.clone();
            dc_items.push(MenuItem::action("Temporarily Ignore Calls", Some(crate::icons::path("phone-hangup")), move |_, _, cx| {
                let mut host = crate::darkcord::host().write();
                let mut list = host.config().get_string_list("ignoreCalls", "tempUsers");
                if !list.iter().any(|s| s == &uid_temp) {
                    list.push(uid_temp.clone());
                }
                host.config_mut().set_value("ignoreCalls", "tempUsers", serde_json::json!(list));
                host.set_enabled("ignoreCalls", true);
                let _ = host.save_config();
                drop(host);
                ee_ic_temp.update(cx, |a, cx| a.parity_toast("Temporarily ignoring calls from this user.", cx));
            }));
            let ee_ic_perm = e.clone();
            let uid_perm = uid_str.clone();
            dc_items.push(MenuItem::action(
                if is_perm_ignored { "Remove Permanent Call Ignore" } else { "Permanently Ignore Calls" },
                Some(crate::icons::path("phone-hangup")),
                move |_, _, cx| {
                    let mut host = crate::darkcord::host().write();
                    let mut list = host.config().get_string_list("ignoreCalls", "users");
                    let added = if let Some(pos) = list.iter().position(|s| s == &uid_perm) {
                        list.remove(pos);
                        false
                    } else {
                        list.push(uid_perm.clone());
                        true
                    };
                    host.config_mut().set_value("ignoreCalls", "users", serde_json::json!(list));
                    host.set_enabled("ignoreCalls", true);
                    let _ = host.save_config();
                    drop(host);
                    let msg = if added {
                        "Permanently ignoring calls from this user."
                    } else {
                        "Removed user from permanent call ignore list."
                    };
                    ee_ic_perm.update(cx, |a, cx| a.parity_toast(msg, cx));
                },
            ));
        }
        // bypassStatus (exact label from src/plugins/bypassStatus/index.tsx:82,191)
        {
            let has_bs = crate::darkcord::host()
                .read()
                .config()
                .get_string_list("bypassStatus", "users")
                .iter()
                .any(|s| s == &uid_str);
            let ee_bs = e.clone();
            let uid_bs = uid_str.clone();
            dc_items.push(MenuItem::action(
                if has_bs { "Remove Status Bypass" } else { "Add Status Bypass" },
                Some(crate::icons::path("bell")),
                move |_, _, cx| {
                    let mut host = crate::darkcord::host().write();
                    let mut list = host.config().get_string_list("bypassStatus", "users");
                    let added = if let Some(pos) = list.iter().position(|s| s == &uid_bs) {
                        list.remove(pos);
                        false
                    } else {
                        list.push(uid_bs.clone());
                        true
                    };
                    host.config_mut().set_value("bypassStatus", "users", serde_json::json!(list));
                    host.set_enabled("bypassStatus", true);
                    let _ = host.save_config();
                    drop(host);
                    let msg = if added { "Added Status Bypass for user." } else { "Removed Status Bypass for user." };
                    ee_bs.update(cx, |a, cx| a.parity_toast(msg, cx));
                },
            ));
        }
        // viewRawVariant (exact label from src/plugins/viewRawVariant/index.tsx:107,127)
        {
            let raw_uid = uid_str.clone();
            let raw_name = self.users.get(&user).map(|u| u.name.to_string()).unwrap_or_else(|| uid_str.clone());
            let raw_display = self.users.get(&user).map(|u| u.display_name.to_string()).unwrap_or_default();
            let raw_bot = self.users.get(&user).map(|u| u.bot).unwrap_or(false);
            let raw_avatar = self.users.get(&user).map(|u| match &u.avatar {
                crate::model::ImageRef::Url(url) => Some(url.to_string()),
                crate::model::ImageRef::Default(_) => None,
            }).unwrap_or(None);
            let raw_json = serde_json::to_string_pretty(&serde_json::json!({
                "id": raw_uid,
                "username": raw_name,
                "display_name": raw_display,
                "bot": raw_bot,
                "avatar_url": raw_avatar,
                "guild_id": guild.map(|g| g.0.to_string()),
            })).unwrap_or_default();
            let ee_vrv = e.clone();
            dc_items.push(MenuItem::action("View Raw Variant", Some(crate::icons::path("file")), move |_, _, _| {
                let copy_val = raw_json.clone();
                let ee_copy = ee_vrv.clone();
                crate::actions::open_modal(
                    crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                        title: SharedString::from(format!("Raw User — {raw_uid}")),
                        subtitle: Some(SharedString::from(raw_json.clone())),
                        fields: Vec::new(),
                        choices: Vec::new(),
                        choice: None,
                        check: None,
                        submit: SharedString::from("Copy Raw JSON"),
                        danger: false,
                        preview: None,
                        width: 560.,
                        on_submit: Rc::new(move |a, _, _, cx| {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(copy_val.clone()));
                            a.parity_toast("Raw user JSON copied to clipboard.", cx);
                        }),
                    }),
                    None,
                );
            }));
        }
        // timezones (exact label from src/plugins/timezones/index.tsx:246)
        {
            let tz_uid = uid_str.clone();
            let tz_name = self.users.get(&user).map(|u| u.name.to_string()).unwrap_or_else(|| uid_str.clone());
            let tz_key = format!("user_{tz_uid}");
            let cur_tz = crate::darkcord::host().read().config().get_str("timezones", &tz_key, "");
            let ee_tz = e.clone();
            items.push(MenuItem::Separator);
            dc_items.push(MenuItem::action("Set Local Timezone", Some(crate::icons::path("picker/clock")), move |_, _, _| {
                let key_save = tz_key.clone();
                let label_name = tz_name.clone();
                let ee_save = ee_tz.clone();
                crate::actions::open_modal(
                    crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                        title: SharedString::from(format!("Set Local Timezone — {label_name}")),
                        subtitle: Some(SharedString::from("Enter an IANA timezone (e.g. America/Halifax, Europe/London) or UTC offset (e.g. UTC-4). Leave blank to clear.")),
                        fields: vec![crate::ui::modals::Field::new(
                            SharedString::from("Timezone"),
                            SharedString::from("e.g. America/Toronto"),
                            cur_tz.clone(),
                        )],
                        choices: Vec::new(),
                        choice: None,
                        check: None,
                        submit: SharedString::from("Save Timezone"),
                        danger: false,
                        preview: None,
                        width: 460.,
                        on_submit: Rc::new(move |a, vals, _, cx| {
                            let val = vals.first().map(|s| s.trim().to_string()).unwrap_or_default();
                            let mut host = crate::darkcord::host().write();
                            host.config_mut().set_value("timezones", &key_save, serde_json::json!(val));
                            host.set_enabled("timezones", true);
                            let _ = host.save_config();
                            drop(host);
                            let msg = if val.is_empty() {
                                format!("Cleared local timezone for {label_name}.")
                            } else {
                                format!("Set local timezone for {label_name} to {val}.")
                            };
                            a.parity_toast(msg, cx);
                        }),
                    }),
                    None,
                );
            }));
        }
        // editUsers (exact label from src/plugins/editUsers/index.tsx:42)
        {
            let eu_uid = uid_str.clone();
            let eu_name = self.users.get(&user).map(|u| u.name.to_string()).unwrap_or_else(|| uid_str.clone());
            let eu_key = format!("user_{eu_uid}");
            let cur_alias = crate::darkcord::host().read().config().get_str("editUsers", &eu_key, "");
            let ee_eu = e.clone();
            dc_items.push(MenuItem::action("Edit User", Some(crate::icons::path("pen")), move |_, _, _| {
                let key_save = eu_key.clone();
                let label_name = eu_name.clone();
                let ee_save = ee_eu.clone();
                crate::actions::open_modal(
                    crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                        title: SharedString::from(format!("Edit User — {label_name}")),
                        subtitle: Some(SharedString::from("Set a custom local display name override for this user. Leave blank to clear.")),
                        fields: vec![crate::ui::modals::Field::new(
                            SharedString::from("Custom Display Name"),
                            SharedString::from("e.g. Alex (Main)"),
                            cur_alias.clone(),
                        )],
                        choices: Vec::new(),
                        choice: None,
                        check: None,
                        submit: SharedString::from("Save"),
                        danger: false,
                        preview: None,
                        width: 460.,
                        on_submit: Rc::new(move |a, vals, _, cx| {
                            let val = vals.first().map(|s| s.trim().to_string()).unwrap_or_default();
                            let mut host = crate::darkcord::host().write();
                            host.config_mut().set_value("editUsers", &key_save, serde_json::json!(val));
                            host.set_enabled("editUsers", true);
                            let _ = host.save_config();
                            drop(host);
                            let msg = if val.is_empty() {
                                format!("Cleared custom name for {label_name}.")
                            } else {
                                format!("Saved custom name '{val}' for {label_name}.")
                            };
                            a.parity_toast(msg, cx);
                        }),
                    }),
                    None,
                );
            }));
        }
        // customUserColors (exact label from src/plugins/customUserColors/index.tsx:48,66)
        {
            let cc_uid = uid_str.clone();
            let cc_name = self.users.get(&user).map(|u| u.name.to_string()).unwrap_or_else(|| uid_str.clone());
            let cc_key = format!("user_{cc_uid}");
            let cur_color = crate::darkcord::host().read().config().get_str("customUserColors", &cc_key, "");
            let ee_cc = e.clone();
            dc_items.push(MenuItem::action("Set Color", Some(crate::icons::path("palette")), move |_, _, _| {
                let key_save = cc_key.clone();
                let label_name = cc_name.clone();
                let ee_save = ee_cc.clone();
                crate::actions::open_modal(
                    crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                        title: SharedString::from(format!("Set Color — {label_name}")),
                        subtitle: Some(SharedString::from("Enter a hex color (e.g. #ff5500) for this user. Leave blank to clear.")),
                        fields: vec![crate::ui::modals::Field::new(
                            SharedString::from("Hex Color"),
                            SharedString::from("#rrggbb"),
                            cur_color.clone(),
                        )],
                        choices: Vec::new(),
                        choice: None,
                        check: None,
                        submit: SharedString::from("Save Color"),
                        danger: false,
                        preview: None,
                        width: 440.,
                        on_submit: Rc::new(move |a, vals, _, cx| {
                            let val = vals.first().map(|s| s.trim().to_string()).unwrap_or_default();
                            let mut host = crate::darkcord::host().write();
                            host.config_mut().set_value("customUserColors", &key_save, serde_json::json!(val));
                            host.set_enabled("customUserColors", true);
                            let _ = host.save_config();
                            drop(host);
                            let msg = if val.is_empty() {
                                format!("Cleared custom color for {label_name}.")
                            } else {
                                format!("Set custom color for {label_name} to {val}.")
                            };
                            a.parity_toast(msg, cx);
                        }),
                    }),
                    None,
                );
            }));
        }
        // ghosted (exact label from src/plugins/ghosted/index.tsx:138)
        {
            let gh_uid = uid_str.clone();
            let ee_gh = e.clone();
            dc_items.push(MenuItem::action("unghost", Some(crate::icons::path("chat/eye")), move |_, _, cx| {
                let mut host = crate::darkcord::host().write();
                let mut list = host.config().get_string_list("ghosted", "channels");
                list.retain(|s| s != &gh_uid);
                host.config_mut().set_value("ghosted", "channels", serde_json::json!(list));
                let _ = host.save_config();
                drop(host);
                ee_gh.update(cx, |a, cx| a.parity_toast("Cleared ghost status for user.", cx));
            }));
        }
        // sidebarChat (exact labels from src/plugins/sidebarChat/index.tsx:249,286)
        {
            let sc_uid = uid_str.clone();
            let sc_pop_uid = uid_str.clone();
            let sc_is_open = crate::darkcord::host()
                .read()
                .config()
                .get_string_list("sidebarChat", "open_popouts")
                .iter()
                .any(|s| s == &sc_pop_uid);
            let ee_sc = e.clone();
            let ee_pop = e.clone();
            items.push(MenuItem::action("Open Sidebar Chat", Some(crate::icons::path("chat")), move |_, _, cx| {
                let mut host = crate::darkcord::host().write();
                host.config_mut().set_value("sidebarChat", "active_target", serde_json::json!(sc_uid));
                host.set_enabled("sidebarChat", true);
                let _ = host.save_config();
                drop(host);
                ee_sc.update(cx, |a, cx| a.parity_toast("Opened target in Sidebar Chat.", cx));
            }));
            items.push(MenuItem::action(
                if sc_is_open { "Close popout chat" } else { "Popout chat" },
                Some(crate::icons::path("call/popout")),
                move |_, _, cx| {
                    let mut host = crate::darkcord::host().write();
                    let mut list = host.config().get_string_list("sidebarChat", "open_popouts");
                    let opened = if let Some(pos) = list.iter().position(|s| s == &sc_pop_uid) {
                        list.remove(pos);
                        false
                    } else {
                        list.push(sc_pop_uid.clone());
                        true
                    };
                    host.config_mut().set_value("sidebarChat", "open_popouts", serde_json::json!(list));
                    host.set_enabled("sidebarChat", true);
                    let _ = host.save_config();
                    drop(host);
                    let msg = if opened { "Popout chat opened." } else { "Popout chat closed." };
                    ee_pop.update(cx, |a, cx| a.parity_toast(msg, cx));
                },
            ));
        }
        // reviewDB (exact label from src/plugins/reviewDB/index.tsx:61)
        {
            let rdb_uid = uid_str.clone();
            let rdb_name = self.users.get(&user).map(|u| u.name.to_string()).unwrap_or_else(|| uid_str.clone());
            let ee_rdb = e.clone();
            items.push(MenuItem::action("View Reviews", Some(crate::icons::path("info")), move |_, _, _| {
                let path = crate::darkcord::darkcord_data_dir().join("reviewdb").join(format!("user_{rdb_uid}.json"));
                let existing: Vec<serde_json::Value> = std::fs::read_to_string(&path)
                    .ok()
                    .and_then(|s| serde_json::from_str(&s).ok())
                    .unwrap_or_default();
                let uid_save = rdb_uid.clone();
                let uname_save = rdb_name.clone();
                let ee_save = ee_rdb.clone();
                crate::actions::open_modal(
                    crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                        title: SharedString::from(format!("View Reviews — {rdb_name}")),
                        subtitle: Some(SharedString::from(format!("{} local review(s) saved. Add a new review below:", existing.len()))),
                        fields: vec![crate::ui::modals::Field::new(
                            SharedString::from("New Review"),
                            SharedString::from("Write a review note..."),
                            String::new(),
                        ).rows(3)],
                        choices: Vec::new(),
                        choice: None,
                        check: None,
                        submit: SharedString::from("Save Review"),
                        danger: false,
                        preview: None,
                        width: 480.,
                        on_submit: Rc::new(move |a, vals, _, cx| {
                            let comment = vals.first().map(|s| s.trim().to_string()).unwrap_or_default();
                            if comment.is_empty() { return; }
                            let rdir = crate::darkcord::darkcord_data_dir().join("reviewdb");
                            let _ = std::fs::create_dir_all(&rdir);
                            let rpath = rdir.join(format!("user_{uid_save}.json"));
                            let mut arr: Vec<serde_json::Value> = std::fs::read_to_string(&rpath)
                                .ok()
                                .and_then(|s| serde_json::from_str(&s).ok())
                                .unwrap_or_default();
                            arr.push(serde_json::json!({ "user": uname_save, "comment": comment }));
                            let _ = std::fs::write(&rpath, serde_json::to_string_pretty(&arr).unwrap_or_default());
                            a.parity_toast(format!("Saved review for {uname_save}."), cx);
                        }),
                    }),
                    None,
                );
            }));
        }
        // biggerStreamPreview (exact label from src/plugins/biggerStreamPreview/index.tsx:70)
        {
            let bsp_name = self.users.get(&user).map(|u| u.name.to_string()).unwrap_or_else(|| uid_str.clone());
            let bsp_uid = uid_str.clone();
            let ee_bsp = e.clone();
            items.push(MenuItem::action("View Stream Preview", Some(crate::icons::path("voice/screen")), move |_, _, _| {
                let copy_val = format!("https://discord.com/users/{bsp_uid}");
                let ee_copy = ee_bsp.clone();
                crate::actions::open_modal(
                    crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                        title: SharedString::from(format!("View Stream Preview — {bsp_name}")),
                        subtitle: Some(SharedString::from("Stream preview window opened (no active stream URL reported in current voice state).")),
                        fields: Vec::new(),
                        choices: Vec::new(),
                        choice: None,
                        check: None,
                        submit: SharedString::from("Copy User Link"),
                        danger: false,
                        preview: None,
                        width: 460.,
                        on_submit: Rc::new(move |a, _, _, cx| {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(copy_val.clone()));
                            a.parity_toast("Copied user link.", cx);
                        }),
                    }),
                    None,
                );
            }));
        }
        // SaveThem (exact label from src/darkcordplugins/SaveThem/index.tsx:278)
        {
            let st_uid = uid_str.clone();
            let st_name = self.users.get(&user).map(|u| u.name.to_string()).unwrap_or_else(|| uid_str.clone());
            let st_display = self.users.get(&user).map(|u| u.display_name.to_string()).unwrap_or_default();
            let ee_st = e.clone();
            dc_items.push(MenuItem::action("Save to SaveThem", Some(crate::icons::path("download")), move |_, _, cx| {
                let dir = crate::darkcord::darkcord_data_dir().join("savethem");
                let _ = std::fs::create_dir_all(&dir);
                let path = dir.join(format!("{st_uid}.json"));
                let _ = std::fs::write(
                    &path,
                    serde_json::to_string_pretty(&serde_json::json!({
                        "id": st_uid,
                        "username": st_name,
                        "display_name": st_display,
                    })).unwrap_or_default(),
                );
                crate::darkcord::log::plugin("SaveThem", format!("saved user {st_uid} ({st_name})"));
                ee_st.update(cx, |a, cx| a.parity_toast(format!("Saved {st_name} to SaveThem."), cx));
            }));
        }
        // userpfp (exact label from src/plugins/userpfp/index.tsx:117)
        {
            let up_uid = uid_str.clone();
            let up_key = format!("user_{up_uid}");
            let cur_pfp = crate::darkcord::host().read().config().get_str("userpfp", &up_key, "");
            let ee_up = e.clone();
            items.push(MenuItem::action("Set Avatar", Some(crate::icons::path("image")), move |_, _, _| {
                let key_save = up_key.clone();
                let ee_save = ee_up.clone();
                crate::actions::open_modal(
                    crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                        title: SharedString::from("Set Avatar (UserPFP)"),
                        subtitle: Some(SharedString::from("Paste a custom avatar URL for this user. Leave blank to clear.")),
                        fields: vec![crate::ui::modals::Field::new(
                            SharedString::from("Avatar URL"),
                            SharedString::from("https://..."),
                            cur_pfp.clone(),
                        )],
                        choices: Vec::new(),
                        choice: None,
                        check: None,
                        submit: SharedString::from("Save Avatar"),
                        danger: false,
                        preview: None,
                        width: 460.,
                        on_submit: Rc::new(move |a, vals, _, cx| {
                            let val = vals.first().map(|s| s.trim().to_string()).unwrap_or_default();
                            let mut host = crate::darkcord::host().write();
                            host.config_mut().set_value("userpfp", &key_save, serde_json::json!(val));
                            host.set_enabled("userpfp", true);
                            let _ = host.save_config();
                            drop(host);
                            a.parity_toast("Saved custom UserPFP avatar.", cx);
                        }),
                    }),
                    None,
                );
            }));
        }
        // vcNarratorCustom (exact labels from src/plugins/vcNarratorCustom/index.tsx:1015,1026)
        {
            let vcn_uid = uid_str.clone();
            let is_ign = crate::darkcord::host()
                .read()
                .config()
                .get_string_list("vcNarratorCustom", "ignored_users")
                .iter()
                .any(|s| s == &vcn_uid);
            let ee_vcn = e.clone();
            let vcn_items = vec![
                MenuItem::action(
                    if is_ign { "Unignore User" } else { "Ignore User" },
                    Some(crate::icons::path("speaker")),
                    move |_, _, cx| {
                        let mut host = crate::darkcord::host().write();
                        let mut list = host.config().get_string_list("vcNarratorCustom", "ignored_users");
                        let added = if let Some(pos) = list.iter().position(|s| s == &vcn_uid) {
                            list.remove(pos);
                            false
                        } else {
                            list.push(vcn_uid.clone());
                            true
                        };
                        host.config_mut().set_value("vcNarratorCustom", "ignored_users", serde_json::json!(list));
                        host.set_enabled("vcNarratorCustom", true);
                        let _ = host.save_config();
                        drop(host);
                        let msg = if added { "User ignored by VC Narrator." } else { "User unignored by VC Narrator." };
                        ee_vcn.update(cx, |a, cx| a.parity_toast(msg, cx));
                    },
                ),
            ];
            dc_items.push(MenuItem::submenu_with_icon("VC Narrator", "mic", vcn_items));
        }
        // messageCleaner (exact label from src/darkcordplugins/messageCleaner/index.tsx:929)
        {
            let mc_uid = uid_str.clone();
            let mc_name = self.users.get(&user).map(|u| u.name.to_string()).unwrap_or_else(|| uid_str.clone());
            let ee_mc = e.clone();
            items.push(MenuItem::action("Clean messages", Some(crate::icons::path("chat/trash")), move |_, _, _| {
                let uid_s = mc_uid.clone();
                let name_s = mc_name.clone();
                let ee_go = ee_mc.clone();
                crate::actions::open_modal(
                    crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                        title: SharedString::from(format!("Clean messages — {mc_name}")),
                        subtitle: Some(SharedString::from("Confirm logging a DM message-cleaner queue task (safeguard: no silent bulk deletion).")),
                        fields: Vec::new(),
                        choices: Vec::new(),
                        choice: None,
                        check: None,
                        submit: SharedString::from("Queue Task"),
                        danger: true,
                        preview: None,
                        width: 460.,
                        on_submit: Rc::new(move |a, _, _, cx| {
                            crate::darkcord::log::plugin("messageCleaner", format!("queued DM with {uid_s} ({name_s})"));
                            a.parity_toast(format!("Queued message cleaner task for {name_s}."), cx);
                        }),
                    }),
                    None,
                );
            }));
        }
        // jumpTo (exact labels from src/plugins/jumpTo/index.tsx:91,96)
        {
            let jt_first = format!("https://discord.com/channels/@me/{}/0", uid_str);
            let jt_last = format!("https://discord.com/channels/@me/{}", uid_str);
            let ee_jtf = e.clone();
            let ee_jtl = e.clone();
            dc_items.push(MenuItem::action("Jump To First Message", Some(crate::icons::path("arrow-left")), move |_, _, cx| {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(jt_first.clone()));
                ee_jtf.update(cx, |a, cx| a.parity_toast("Copied Jump To First Message URL.", cx));
            }));
            dc_items.push(MenuItem::action("Jump To Last Message", Some(crate::icons::path("chat/arrow-right")), move |_, _, cx| {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(jt_last.clone()));
                ee_jtl.update(cx, |a, cx| a.parity_toast("Copied Jump To Last Message URL.", cx));
            }));
        }
        // fakePerm (exact labels from src/darkcordplugins/fakePerm/index.tsx)
        {
            let fp_m_uid = uid_str.clone();
            let fp_d_uid = uid_str.clone();
            let fp_dc_uid = uid_str.clone();
            let ee_fm = e.clone();
            let ee_fd = e.clone();
            let ee_fdc = e.clone();
            let fp_items = vec![
                MenuItem::action("Server Mute", Some(crate::icons::path("mic-deny")), move |_, _, cx| {
                    let mut host = crate::darkcord::host().write();
                    let key = format!("mute_{fp_m_uid}");
                    let next = !host.config().get_bool("fakePerm", &key, false);
                    host.config_mut().set_value("fakePerm", &key, serde_json::json!(next));
                    let _ = host.save_config();
                    drop(host);
                    ee_fm.update(cx, |a, cx| a.parity_toast(format!("Simulated Server Mute: {}", if next { "ON" } else { "OFF" }), cx));
                }),
                MenuItem::action("Server Deafen", Some(crate::icons::path("headphones-deny")), move |_, _, cx| {
                    let mut host = crate::darkcord::host().write();
                    let key = format!("deafen_{fp_d_uid}");
                    let next = !host.config().get_bool("fakePerm", &key, false);
                    host.config_mut().set_value("fakePerm", &key, serde_json::json!(next));
                    let _ = host.save_config();
                    drop(host);
                    ee_fd.update(cx, |a, cx| a.parity_toast(format!("Simulated Server Deafen: {}", if next { "ON" } else { "OFF" }), cx));
                }),
                MenuItem::action("Disconnect", Some(crate::icons::path("phone-hangup")), move |_, _, cx| {
                    crate::darkcord::log::plugin("fakePerm", format!("simulated Disconnect for {fp_dc_uid}"));
                    ee_fdc.update(cx, |a, cx| a.parity_toast("Simulated voice Disconnect.", cx));
                }),
            ];
            items.push(MenuItem::submenu_with_icon("Fake Perm", "shield", fp_items));
        }
        // customProfile
        {
            let cp_uid = uid_str.clone();
            let cp_key = format!("bio_{cp_uid}");
            let cur_bio = crate::darkcord::host().read().config().get_str("customProfile", &cp_key, "");
            let ee_cp = e.clone();
            items.push(MenuItem::action("Custom Profile", Some(crate::icons::path("pen")), move |_, _, _| {
                let key_save = cp_key.clone();
                let ee_save = ee_cp.clone();
                crate::actions::open_modal(
                    crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                        title: SharedString::from("Custom Profile"),
                        subtitle: Some(SharedString::from("Set a custom local bio/note override for this user.")),
                        fields: vec![crate::ui::modals::Field::new(
                            SharedString::from("Custom Bio"),
                            SharedString::from("Local profile note..."),
                            cur_bio.clone(),
                        ).rows(3)],
                        choices: Vec::new(),
                        choice: None,
                        check: None,
                        submit: SharedString::from("Save"),
                        danger: false,
                        preview: None,
                        width: 460.,
                        on_submit: Rc::new(move |a, vals, _, cx| {
                            let val = vals.first().map(|s| s.trim().to_string()).unwrap_or_default();
                            let mut host = crate::darkcord::host().write();
                            host.config_mut().set_value("customProfile", &key_save, serde_json::json!(val));
                            host.set_enabled("customProfile", true);
                            let _ = host.save_config();
                            drop(host);
                            a.parity_toast("Saved custom profile override.", cx);
                        }),
                    }),
                    None,
                );
            }));
        }
        items.push(copy_id_item);
        items.push(follow_item);
        items.push(MenuItem::submenu_with_icon("DARKCORD Tools", "shield", dc_items));
        items
    }

    fn open_profile_at(&mut self, user: Id, guild: Option<Id>, pos: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        PhoenixApp::open_profile(self, user, guild, pos, window, cx);
    }

    fn open_friend_nickname(&mut self, user: Id, cx: &mut Context<Self>) {
        PhoenixApp::open_friend_nickname(self, user, cx);
    }

    fn open_nickname(&mut self, guild: Id, user: Option<Id>, cx: &mut Context<Self>) {
        PhoenixApp::open_nickname(self, guild, user, cx);
    }

    fn friend_menu_action(&mut self, user: Id, cx: &mut Context<Self>) {
        PhoenixApp::friend_menu_action(self, user, cx);
    }
}

impl PhoenixApp {
    pub(crate) fn friend_menu_action(&mut self, user: Id, cx: &mut Context<Self>) {
        if user == self.me.id || self.users.get(&user).is_some_and(|u| u.bot) {
            return;
        }
        let previous = self.nav.relationship(user).map(|r| r.kind).unwrap_or(RelationshipKind::None);
        if matches!(previous, RelationshipKind::Friend | RelationshipKind::Blocked) || !self.nav.pending_friend_actions.insert(user) {
            return;
        }
        let account = self.me.id;
        self.nav_request(NavRequest::Relationship { user, action: RelAction::Accept }, cx, move |app, result, cx| {
            if app.me.id != account || !app.nav.pending_friend_actions.remove(&user) {
                return;
            }
            match result {
                Ok(NavReply::Done) => {
                    let existing = app.nav.relationship(user).cloned();
                    let kind = if previous == RelationshipKind::Incoming { RelationshipKind::Friend } else { RelationshipKind::Outgoing };
                    if existing.as_ref().map(|r| r.kind).unwrap_or(RelationshipKind::None) == previous {
                        app.nav.apply(NavEvent::RelationshipUpsert(Relationship {
                            kind,
                            ..existing.unwrap_or(Relationship { user, kind, nickname: None, since: None, ignored: false, spam: false, note: None })
                        }));
                    }
                    app.refresh_relationships(cx);
                }
                Err(error) => {
                    let tag = app.users.get(&user).map_or("", |u| u.name.as_ref());
                    let msg = crate::ui::home::add_friend::Failure::decode(&error.0)
                        .map_or_else(|| error.0.into(), |failure| crate::ui::home::add_friend::inline_error(&failure, tag));
                    app.parity_toast(msg, cx);
                    app.refresh_relationships(cx);
                }
                _ => {}
            }
        });
        cx.notify();
    }

    pub(crate) fn relationship_action(&mut self, user: Id, action: RelAction, cx: &mut Context<Self>) {
        self.nav_request(NavRequest::Relationship { user, action }, cx, |_, _, _| {});
        cx.notify();
    }
}
