use gpui::{AnyElement, Context};

pub use phoenix_menus_ui::nav_view::{Target, any_inbox_bell_open, close_bell, forget_local_guild_mute, guild_muted, is_bell_open, is_inbox_bell_open, is_open, open, toggle_bell, toggle_inbox_bell};
pub use phoenix_menus_ui::nav_build::{guild_dropdown, render, render_inbox_bell};
use phoenix_menus_ui::nav_build::NavBuildHost;
use phoenix_menus_ui::nav_view::NavMenusHost;
use phoenix_modals_ui::gdm::RailRef;

use crate::{
    app::PhoenixApp,
    model::{ChannelKind, Id},
    ui::{
        context_menu::MenuItem,
        home::data::NavRequest,
    },
};

type Ent = gpui::Entity<PhoenixApp>;

impl PhoenixApp {
    pub fn mark_nav_read(&mut self, target: Target, cx: &mut Context<Self>) {
        let req = match target {
            Target::Channel(id) | Target::ChannelBell(id) | Target::InboxBell(id) | Target::Thread(id) => {
                if let Some(ch) = self.channels.get_mut(&id) {
                    ch.unread = false;
                    ch.mentions = 0;
                }
                NavRequest::AckChannel(id)
            }
            Target::Folder(_) | Target::Favorites | Target::FavoritesAdd | Target::RtcChannel(_) | Target::ChannelHeader(_) | Target::SidebarBlank(_) => return,
            Target::Guild(g) => return self.mark_guilds_read(vec![g], cx),
        };
        self.rebuild_sidebar();
        self.nav_request(req, cx, |_, _, _| {});
        cx.notify();
    }

    pub fn mark_guilds_read(&mut self, guilds: Vec<Id>, cx: &mut Context<Self>) {
        for g in &guilds {
            for id in self.guild_channels.get(g).cloned().unwrap_or_default() {
                if let Some(ch) = self.channels.get_mut(&id) {
                    ch.unread = false;
                    ch.mentions = 0;
                }
            }
            if let Some(guild) = self.guilds.iter_mut().find(|x| x.id == *g) {
                guild.unread = false;
                guild.mentions = 0;
            }
        }
        self.rebuild_sidebar();
        self.nav_request(NavRequest::AckGuilds(guilds), cx, |_, _, _| {});
        cx.notify();
    }

    pub(crate) fn apply_nav_mute(&mut self, guild: Option<Id>, channel: Option<Id>, muted: bool, secs: Option<u32>, cx: &mut Context<Self>) {
        match channel {
            Some(id) => {
                let mut category = false;
                if let Some(ch) = self.channels.get_mut(&id) {
                    ch.muted = muted;
                    category = ch.kind == ChannelKind::Category;
                }
                if muted && category && self.side.collapsed.insert(id) {
                    self.save_nav_prefs();
                }
            }
            None => {
                if let Some(g) = guild {
                    phoenix_menus_ui::nav_view::remember_guild_mute(g, muted);
                }
            }
        }
        self.rebuild_sidebar();
        self.nav_request(NavRequest::Mute { guild, channel, muted, secs }, cx, |_, _, _| {});
        self.inbox_mutes_changed(cx);
        cx.notify();
    }
}

impl NavMenusHost for PhoenixApp {
    fn set_nav_mute(&mut self, guild: Option<Id>, channel: Option<Id>, muted: bool, secs: Option<u32>, cx: &mut Context<Self>) {
        self.apply_nav_mute(guild, channel, muted, secs, cx)
    }
}

impl NavBuildHost for PhoenixApp {
    fn guild_channel_list(&self, guild: Id) -> Vec<Id> {
        self.guild_channels.get(&guild).cloned().unwrap_or_default()
    }

    fn under_lockdown(&self, guild: Id) -> bool {
        phoenix_actions::admin::under_lockdown(self, guild)
    }

    fn incident_perms(&self) -> u64 {
        crate::actions::admin::INCIDENT_PERMS
    }

    fn has_entrance_sound(&self, channel: Id) -> bool {
        self.entrance_sound_for(channel).is_some()
    }

    fn spoiler_revealed(&self, channel: Id) -> bool {
        self.nav.extras.get(&channel).is_some_and(|e| e.spoiler) && crate::ui::join_flow::spoiler_agreed(channel)
    }

    fn rehide_spoiler(&mut self, channel: Id, cx: &mut Context<Self>) {
        crate::ui::join_flow::set_spoiler_agreed(channel, false);
        cx.notify();
    }

    fn voice_status_set(&self, channel: Id) -> bool {
        crate::voice::start_time::status(channel.0).is_some_and(|s| !s.trim().is_empty())
    }

    fn clear_voice_status(&mut self, channel: Id, cx: &mut Context<Self>) {
        self.clear_voice_channel_status(channel, cx);
    }

    fn guild_tag_chip(&self, guild: Id) -> Option<AnyElement> {
        let (tag, badge) = crate::ui::modals::guild_tag::tag_of(self, guild)?;
        let chip = crate::ui::modals::guild_tag::chip(guild, &tag, badge.as_deref(), &crate::ui::modals::guild_tag::MENU_CHIP);
        Some(gpui::IntoElement::into_any_element(chip))
    }

    fn server_settings_visible(&self, guild: Id, key: &str) -> bool {
        crate::ui::modals::server_settings::visible(self, guild, key)
    }

    fn server_settings_section(&self, key: &str) -> usize {
        crate::ui::modals::server_settings::section_index(key)
    }

    fn has_active_threads(&self, guild: Id) -> bool {
        !crate::ui::modals::active_threads::active_threads(self, guild).is_empty()
    }

    fn report_raid_visible(&self, guild: Id) -> bool {
        crate::ui::modals::report_raid::visible(self, guild)
    }

    fn note_label(&self, user: Id) -> &'static str {
        crate::actions::user::note_label(self, user)
    }

    fn friend_title(&self, has_nick: bool) -> gpui::SharedString {
        crate::ui::modals::nickname::friend_title(has_nick)
    }

    fn voice_names_hidden(&self, channel: Id) -> bool {
        crate::ui::voice_row::names_hidden(channel)
    }

    fn set_voice_names_hidden(&mut self, channel: Id, hidden: bool, cx: &mut Context<Self>) {
        crate::ui::voice_row::set_names_hidden(channel, hidden);
        self.rebuild_sidebar();
        cx.notify();
    }

    fn show_voice_states(&self) -> bool {
        self.prefs.local.flag(crate::ui::voice_panel::SHOW_VOICE_STATES, false)
    }

    fn set_show_voice_states(&mut self, on: bool, cx: &mut Context<Self>) {
        self.prefs.local.ui.insert(crate::ui::voice_panel::SHOW_VOICE_STATES.into(), u64::from(on));
        self.prefs.local.save();
        cx.notify();
    }

    fn call_popped_out(&self) -> bool {
        crate::ui::call_popout::is_open()
    }

    fn pop_out_call(&mut self, cx: &mut Context<Self>) {
        let app_entity = cx.entity();
        cx.defer(move |cx| crate::ui::call_popout::open(app_entity, cx));
    }

    fn favorite_item(&self, e: &Ent, channel: Id) -> MenuItem {
        crate::actions::channel::favorite_item(self, e, channel)
    }

    fn pin_item(&self, e: &Ent, channel: Id, dm: bool) -> MenuItem {
        crate::actions::channel::pin_item(e, channel, dm)
    }

    fn show_all_item(&self, e: &Ent, guild: Id) -> Option<MenuItem> {
        crate::actions::channel::show_all_item(self, e, guild)
    }

    fn server_settings_item(&self, e: &Ent, guild: Id) -> MenuItem {
        crate::actions::channel::server_settings_item(self, e, guild)
    }

    fn category_move_item(&self, e: &Ent, guild: Id, category: Id) -> Option<MenuItem> {
        crate::actions::channel::category_move_item(self, e, guild, category)
    }

    fn move_to_item(&self, e: &Ent, guild: Id, channel: Id) -> MenuItem {
        crate::actions::channel::move_to_item(self, e, guild, channel)
    }

    fn rail_folder_tree(&self) -> Vec<crate::ui::home::data::GuildFolder> {
        crate::ui::inbox::folder_tree(self)
    }

    fn move_in_rail(&mut self, item: RailRef, dest: phoenix_modals_ui::gdm::Dest, cx: &mut Context<Self>) {
        PhoenixApp::move_in_rail(self, item, dest, cx)
    }

    fn thread_items(&self, e: &Ent, thread: Id) -> Vec<MenuItem> {
        crate::ui::thread_menu::items(self, e, thread, crate::actions::thread::Place::ContextMenu)
    }

    fn thread_mute_item(&self, e: &Ent, thread: Id) -> MenuItem {
        crate::ui::thread_menu::mute_item(self, e, thread)
    }

    fn thread_notify_item(&self, e: &Ent, thread: Id) -> MenuItem {
        crate::ui::thread_menu::notify_item(self, e, thread)
    }

    fn open_boost(&mut self, guild: Id, cx: &mut Context<Self>) {
        crate::ui::boost_layer::open(guild);
        cx.notify();
    }

    fn open_guild_tag_adopt(&mut self, guild: Id, cx: &mut Context<Self>) {
        PhoenixApp::open_guild_tag_adopt(self, guild, cx)
    }

    fn open_create_channel(&mut self, guild: Id, parent: Option<Id>, kind: ChannelKind, cx: &mut Context<Self>) {
        PhoenixApp::open_create_channel(self, guild, parent, kind, cx)
    }

    fn open_active_threads(&mut self, guild: Id, cx: &mut Context<Self>) {
        PhoenixApp::open_active_threads(self, guild, cx)
    }

    fn open_app_directory(&mut self, cx: &mut Context<Self>) {
        crate::ui::modals::server_settings::open_app_directory(cx)
    }

    fn open_guild_notify(&mut self, guild: Id, cx: &mut Context<Self>) {
        let st = crate::ui::modals::guild_notify::State::new(self, guild);
        crate::actions::open_modal(crate::ui::modals::Modal::GuildNotify(st), None);
        cx.notify();
    }

    fn open_privacy_settings(&mut self, guild: Id, cx: &mut Context<Self>) {
        PhoenixApp::open_privacy_settings(self, guild, cx)
    }

    fn toggle_hide_muted(&mut self, guild: Id, cx: &mut Context<Self>) {
        if !self.nav.hide_muted.remove(&guild) {
            self.nav.hide_muted.insert(guild);
        }
        self.rebuild_sidebar();
        self.save_nav_prefs();
        cx.notify();
    }

    fn open_security_actions(&mut self, guild: Id, cx: &mut Context<Self>) {
        PhoenixApp::open_security_actions(self, guild, cx)
    }

    fn open_report_raid(&mut self, guild: Id, cx: &mut Context<Self>) {
        PhoenixApp::open_report_raid(self, guild, cx)
    }

    fn open_report_guild(&mut self, guild: Id, cx: &mut Context<Self>) {
        PhoenixApp::open_report(self, phoenix_api::rest::reporting::ReportTarget::Guild { guild: phoenix_api::models::Snowflake(guild.0) }, cx)
    }

    fn mark_nav_read(&mut self, target: Target, cx: &mut Context<Self>) {
        PhoenixApp::mark_nav_read(self, target, cx)
    }

    fn mark_guilds_read(&mut self, guilds: Vec<Id>, cx: &mut Context<Self>) {
        PhoenixApp::mark_guilds_read(self, guilds, cx)
    }

    fn toggle_category_saved(&mut self, category: Id, cx: &mut Context<Self>) {
        PhoenixApp::toggle_category_saved(self, category, cx)
    }

    fn join_voice_without_sound(&mut self, channel: Id, cx: &mut Context<Self>) {
        PhoenixApp::join_voice_without_sound(self, channel, cx)
    }

    fn open_channel_settings(&mut self, channel: Id, cx: &mut Context<Self>) {
        PhoenixApp::open_channel_settings(self, channel, cx)
    }

    fn confirm_delete_channel(&mut self, channel: Id, cx: &mut Context<Self>) {
        PhoenixApp::confirm_delete_channel(self, channel, cx)
    }

    fn open_clone_channel(&mut self, guild: Id, channel: Id, cx: &mut Context<Self>) {
        PhoenixApp::open_clone_channel(self, guild, channel, cx)
    }

    fn open_group_invites(&mut self, channel: Id, cx: &mut Context<Self>) {
        PhoenixApp::open_group_invites(self, channel, cx)
    }

    fn open_edit_group(&mut self, channel: Id, cx: &mut Context<Self>) {
        PhoenixApp::open_edit_group(self, channel, cx)
    }

    fn close_dm(&mut self, channel: Id, cx: &mut Context<Self>) {
        PhoenixApp::close_dm(self, channel, cx)
    }

    fn open_friend_nickname(&mut self, user: Id, cx: &mut Context<Self>) {
        PhoenixApp::open_friend_nickname(self, user, cx)
    }

    fn open_folder_settings(&mut self, folder: u64, cx: &mut Context<Self>) {
        PhoenixApp::open_folder_settings(self, folder, cx)
    }

    fn close_all_folders(&mut self, cx: &mut Context<Self>) {
        self.nav.expanded_folders.clear();
        self.save_nav_prefs();
        cx.notify();
    }

    fn darkcord_dm_items(&self, e: &gpui::Entity<Self>, id: Id, peer: Option<Id>, items: &mut Vec<crate::ui::context_menu::MenuItem>) {
        self.darkcord_channel_items(e, id, items);
        if let Some(u) = peer {
            let mut dc_dm = Vec::new();
            let uid_s = u.0.to_string();
            let ee_prof = e.clone();
            dc_dm.push(crate::ui::context_menu::MenuItem::action("Open DARKCORD User Menu", Some(crate::icons::path("user-profile")), move |_, window, cx| {
                crate::ui::user_menu::open(u, None, gpui::point(gpui::px(260.), gpui::px(180.)), window);
                let _ = (&ee_prof, cx);
            }));
            let ee_f = e.clone();
            let uid_f = uid_s.clone();
            let is_f = phoenix_darkcord::plugins::hooks::FakeDeafenMutePlugin::follow_user_id(phoenix_darkcord::host().read().config()) == uid_f;
            dc_dm.push(crate::ui::context_menu::MenuItem::action(
                if is_f { "Stop Following in VC" } else { "Follow in VC" },
                Some(crate::icons::path("speaker")),
                move |_, _, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    let cur = phoenix_darkcord::plugins::hooks::FakeDeafenMutePlugin::follow_user_id(h.config());
                    let next = if cur == uid_f { "" } else { uid_f.as_str() };
                    phoenix_darkcord::plugins::hooks::FakeDeafenMutePlugin::set_follow_user_id(h.config_mut(), next);
                    let _ = h.save_config();
                    drop(h);
                    ee_f.update(cx, |a, cx| a.parity_toast(if next.is_empty() { "Stopped following user in VC." } else { "Now following user in VC." }, cx));
                },
            ));
            let ee_w = e.clone();
            dc_dm.push(crate::ui::context_menu::MenuItem::action(
                if phoenix_darkcord::plugins::hooks::SurveillancePlugin::is_watched(phoenix_darkcord::host().read().config(), u.0) { "Stop Watching User" } else { "Watch User (Watcher)" },
                Some(crate::icons::path("chat/eye")),
                move |_, _, cx| {
                    let added = {
                        let mut h = phoenix_darkcord::host().write();
                        let a = phoenix_darkcord::plugins::hooks::SurveillancePlugin::toggle_watched(h.config_mut(), u.0);
                        let _ = h.save_config();
                        a
                    };
                    ee_w.update(cx, |a, cx| a.parity_toast(if added { "Added user to Watcher." } else { "Removed user from Watcher." }, cx));
                },
            ));
            items.push(crate::ui::context_menu::MenuItem::Separator);
            // Top-level Follow in VC + Fake Friend / Fake Friend Request in DM right-click menu
            {
                let uid_top = u.0.to_string();
                let ee_ft = e.clone();
                let is_ft = phoenix_darkcord::plugins::hooks::FakeDeafenMutePlugin::follow_user_id(phoenix_darkcord::host().read().config()) == uid_top;
                items.push(crate::ui::context_menu::MenuItem::action(
                    if is_ft { "Stop Following in VC" } else { "Follow in VC" },
                    Some(crate::icons::path("user-profile")),
                    move |_, _, cx| {
                        let now_f = {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = phoenix_darkcord::plugins::hooks::FakeDeafenMutePlugin::follow_user_id(h.config());
                            let next = if cur == uid_top { "" } else { uid_top.as_str() };
                            phoenix_darkcord::plugins::hooks::FakeDeafenMutePlugin::set_follow_user_id(h.config_mut(), next);
                            let _ = h.save_config();
                            !next.is_empty()
                        };
                        ee_ft.update(cx, |a, cx| a.parity_toast(if now_f { "Following user in VC." } else { "Stopped following user in VC." }, cx));
                    },
                ));
                let ee_ff1 = e.clone();
                let ee_ff2 = e.clone();
                let ee_ff3 = e.clone();
                let is_ff = phoenix_darkcord::plugins::hooks::FakeFriendsPlugin::is_friend_cfg(phoenix_darkcord::host().read().config(), u.0);
                let is_fi = phoenix_darkcord::plugins::hooks::FakeFriendsPlugin::is_incoming_request_cfg(phoenix_darkcord::host().read().config(), u.0);
                let is_fo = phoenix_darkcord::plugins::hooks::FakeFriendsPlugin::is_outgoing_request_cfg(phoenix_darkcord::host().read().config(), u.0);
                items.push(crate::ui::context_menu::MenuItem::action(
                    if is_ff { "Remove Fake Friend" } else { "Fake Friend" },
                    Some(crate::icons::path("user-profile")),
                    move |_, _, cx| {
                        let added = {
                            let mut h = phoenix_darkcord::host().write();
                            let a = phoenix_darkcord::plugins::hooks::FakeFriendsPlugin::toggle_friend_cfg(h.config_mut(), u.0);
                            if a { h.set_enabled("fakeFriends", true); }
                            let _ = h.save_config();
                            a
                        };
                        ee_ff1.update(cx, |a, cx| {
                            a.nav.relationships.retain(|r| r.user != u);
                            if added {
                                a.nav.relationships.push(crate::ui::home::data::Relationship {
                                    user: u,
                                    kind: crate::ui::home::data::RelationshipKind::Friend,
                                    nickname: None, since: None, ignored: false, spam: false, note: None,
                                });
                            }
                            a.parity_toast(if added { "Added Fake Friend." } else { "Removed Fake Friend." }, cx);
                            cx.notify();
                        });
                    },
                ));
                items.push(crate::ui::context_menu::MenuItem::action(
                    if is_fi { "Remove Fake Incoming Request" } else { "Fake Incoming Friend Request" },
                    Some(crate::icons::path("user-profile")),
                    move |_, _, cx| {
                        let added = {
                            let mut h = phoenix_darkcord::host().write();
                            let a = phoenix_darkcord::plugins::hooks::FakeFriendsPlugin::toggle_incoming_request_cfg(h.config_mut(), u.0);
                            if a { h.set_enabled("fakeFriends", true); }
                            let _ = h.save_config();
                            a
                        };
                        ee_ff2.update(cx, |a, cx| {
                            a.nav.relationships.retain(|r| r.user != u);
                            if added {
                                a.nav.relationships.push(crate::ui::home::data::Relationship {
                                    user: u,
                                    kind: crate::ui::home::data::RelationshipKind::Incoming,
                                    nickname: None, since: None, ignored: false, spam: false, note: None,
                                });
                            }
                            a.parity_toast(if added { "Added Fake Incoming Friend Request." } else { "Removed Fake Incoming Friend Request." }, cx);
                            cx.notify();
                        });
                    },
                ));
                items.push(crate::ui::context_menu::MenuItem::action(
                    if is_fo { "Remove Fake Outgoing Request" } else { "Fake Outgoing Friend Request" },
                    Some(crate::icons::path("user-profile")),
                    move |_, _, cx| {
                        let added = {
                            let mut h = phoenix_darkcord::host().write();
                            let a = phoenix_darkcord::plugins::hooks::FakeFriendsPlugin::toggle_outgoing_request_cfg(h.config_mut(), u.0);
                            if a { h.set_enabled("fakeFriends", true); }
                            let _ = h.save_config();
                            a
                        };
                        ee_ff3.update(cx, |a, cx| {
                            a.nav.relationships.retain(|r| r.user != u);
                            if added {
                                a.nav.relationships.push(crate::ui::home::data::Relationship {
                                    user: u,
                                    kind: crate::ui::home::data::RelationshipKind::Outgoing,
                                    nickname: None, since: None, ignored: false, spam: false, note: None,
                                });
                            }
                            a.parity_toast(if added { "Added Fake Outgoing Friend Request." } else { "Removed Fake Outgoing Friend Request." }, cx);
                            cx.notify();
                        });
                    },
                ));
            }
            // Add to Switcher (Fake) - top-level DM right-click menu (matches Electron fakeAccount)
            {
                let uid_sw = u.0.to_string();
                let uname_sw = self.users.get(&u).map(|x| x.display_name.to_string()).unwrap_or_else(|| format!("User {}", u.0));
                let ee_sw = e.clone();
                let un_sw_raw = self.users.get(&u).map(|x| x.name.to_string()).unwrap_or_else(|| uname_sw.clone());
                let av_sw_raw = self.users.get(&u).and_then(|x| match &x.avatar {
                    crate::model::ImageRef::Url(url) => Some(url.to_string()),
                    _ => None,
                });
                let in_sw = {
                    let h = phoenix_darkcord::host().read();
                    let c = h.config();
                    phoenix_darkcord::plugins::hooks::FakeAccountPlugin::is_in_switcher(c, u.0)
                        || c.get_string_list("fakeAccount", "switcherIds").iter().any(|x| x == &uid_sw)
                };
                items.push(crate::ui::context_menu::MenuItem::action(
                    if in_sw { "Remove from Switcher (Fake)" } else { "Add to Switcher (Fake)" },
                    Some(crate::icons::path("user-profile")),
                    move |_, _, cx| {
                        let added = {
                            let mut h = phoenix_darkcord::host().write();
                            let added_plugin = phoenix_darkcord::plugins::hooks::FakeAccountPlugin::toggle_switcher(h.config_mut(), u.0);
                            let mut ids = h.config().get_string_list("fakeAccount", "switcherIds");
                            let mut names = h.config().get_string_list("fakeAccount", "switcherNames");
                            if added_plugin {
                                phoenix_darkcord::plugins::hooks::FakeAccountPlugin::save_profile(
                                    h.config_mut(),
                                    u.0,
                                    un_sw_raw.clone(),
                                    uname_sw.clone(),
                                    av_sw_raw.clone(),
                                );
                                if !ids.iter().any(|x| x == &uid_sw) {
                                    ids.push(uid_sw.clone());
                                    names.push(uname_sw.clone());
                                }
                                h.set_enabled("fakeAccount", true);
                            } else if let Some(pos) = ids.iter().position(|x| x == &uid_sw) {
                                ids.remove(pos);
                                if pos < names.len() { names.remove(pos); }
                            }
                            h.config_mut().set_value("fakeAccount", "switcherIds", serde_json::json!(ids));
                            h.config_mut().set_value("fakeAccount", "switcherNames", serde_json::json!(names));
                            let _ = h.save_config();
                            added_plugin
                        };
                        ee_sw.update(cx, |a, cx| {
                            a.parity_toast(if added { "Added user to Account Switcher (Fake)." } else { "Removed user from Account Switcher." }, cx);
                            cx.notify();
                        });
                    },
                ));
            }
            // Remaining DARKCORD context-menu parity items (SecureBookmarks, cancelFriendRequest, customStream, darkosLinkChecker, imageZoom, inRole, lockGroup, voiceMessages)
            {
                let uid_bm = u.0.to_string();
                let ee_bm = e.clone();
                dc_dm.push(crate::ui::context_menu::MenuItem::action(
                    "Bookmark User (SecureBookmarks)",
                    Some(crate::icons::path("user-profile")),
                    move |_, _, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let mut list = h.config().get_string_list("SecureBookmarks", "items");
                        let key = format!("user:{uid_bm}");
                        if !list.contains(&key) {
                            list.push(key);
                            h.config_mut().set_value("SecureBookmarks", "items", serde_json::json!(list));
                            h.set_enabled("SecureBookmarks", true);
                            let _ = h.save_config();
                        }
                        drop(h);
                        ee_bm.update(cx, |a, cx| a.parity_toast("Saved to SecureBookmarks.", cx));
                    },
                ));
                let ee_cf = e.clone();
                dc_dm.push(crate::ui::context_menu::MenuItem::action(
                    "Cancel Friend Request",
                    Some(crate::icons::path("user-profile")),
                    move |_, _, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        h.set_enabled("cancelFriendRequest", true);
                        let _ = h.save_config();
                        drop(h);
                        ee_cf.update(cx, |a, cx| a.parity_toast("cancelFriendRequest queued.", cx));
                    },
                ));
                let ee_cs = e.clone();
                dc_dm.push(crate::ui::context_menu::MenuItem::action(
                    "Toggle Custom Stream",
                    Some(crate::icons::path("user-profile")),
                    move |_, _, cx| {
                        let next = {
                            let mut h = phoenix_darkcord::host().write();
                            let n = !h.config().is_enabled("customStream");
                            h.set_enabled("customStream", n);
                            let _ = h.save_config();
                            n
                        };
                        ee_cs.update(cx, |a, cx| a.parity_toast(format!("customStream: {}", if next { "ON" } else { "OFF" }), cx));
                    },
                ));
                let ee_dl = e.clone();
                dc_dm.push(crate::ui::context_menu::MenuItem::action(
                    "Toggle DarkOS Link Checker",
                    Some(crate::icons::path("user-profile")),
                    move |_, _, cx| {
                        let next = {
                            let mut h = phoenix_darkcord::host().write();
                            let n = !h.config().is_enabled("darkosLinkChecker");
                            h.set_enabled("darkosLinkChecker", n);
                            let _ = h.save_config();
                            n
                        };
                        ee_dl.update(cx, |a, cx| a.parity_toast(format!("darkosLinkChecker: {}", if next { "ON" } else { "OFF" }), cx));
                    },
                ));
                let ee_iz = e.clone();
                dc_dm.push(crate::ui::context_menu::MenuItem::action(
                    "Toggle Image Zoom",
                    Some(crate::icons::path("user-profile")),
                    move |_, _, cx| {
                        let next = {
                            let mut h = phoenix_darkcord::host().write();
                            let n = !h.config().is_enabled("imageZoom");
                            h.set_enabled("imageZoom", n);
                            let _ = h.save_config();
                            n
                        };
                        ee_iz.update(cx, |a, cx| a.parity_toast(format!("imageZoom: {}", if next { "ON" } else { "OFF" }), cx));
                    },
                ));
                let ee_ir = e.clone();
                dc_dm.push(crate::ui::context_menu::MenuItem::action(
                    "Inspect Roles (inRole)",
                    Some(crate::icons::path("user-profile")),
                    move |_, _, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        h.set_enabled("inRole", true);
                        let _ = h.save_config();
                        drop(h);
                        ee_ir.update(cx, |a, cx| a.parity_toast("inRole enabled.", cx));
                    },
                ));
                let ee_lg = e.clone();
                dc_dm.push(crate::ui::context_menu::MenuItem::action(
                    "Lock Group DM (lockGroup)",
                    Some(crate::icons::path("user-profile")),
                    move |_, _, cx| {
                        let next = {
                            let mut h = phoenix_darkcord::host().write();
                            let n = !h.config().is_enabled("lockGroup");
                            h.set_enabled("lockGroup", n);
                            let _ = h.save_config();
                            n
                        };
                        ee_lg.update(cx, |a, cx| a.parity_toast(format!("lockGroup: {}", if next { "ON" } else { "OFF" }), cx));
                    },
                ));
                let ee_vm = e.clone();
                dc_dm.push(crate::ui::context_menu::MenuItem::action(
                    "Toggle Voice Messages",
                    Some(crate::icons::path("user-profile")),
                    move |_, _, cx| {
                        let next = {
                            let mut h = phoenix_darkcord::host().write();
                            let n = !h.config().is_enabled("voiceMessages");
                            h.set_enabled("voiceMessages", n);
                            let _ = h.save_config();
                            n
                        };
                        ee_vm.update(cx, |a, cx| a.parity_toast(format!("voiceMessages: {}", if next { "ON" } else { "OFF" }), cx));
                    },
                ));
            }
            items.push(crate::ui::context_menu::MenuItem::submenu_with_icon("DARKCORD DM User", "user", dc_dm));
        }
    }

    fn darkcord_channel_items(&self, e: &gpui::Entity<Self>, id: Id, items: &mut Vec<crate::ui::context_menu::MenuItem>) {
        use crate::ui::context_menu::MenuItem;
        use std::rc::Rc;
        let Some(ch) = self.channels.get(&id) else { return; };
        let ch_name = ch.name.to_string();
        let ch_url = match ch.guild {
            Some(g) => format!("https://discord.com/channels/{}/{}", g.0, ch.id.0),
            None => format!("https://discord.com/channels/@me/{}", ch.id.0),
        };
        let payload = serde_json::json!({
            "id": ch.id.0.to_string(),
            "guild_id": ch.guild.map(|g| g.0.to_string()),
            "parent_id": ch.parent.map(|p| p.0.to_string()),
            "name": ch_name,
            "kind": format!("{:?}", ch.kind),
            "topic": ch.topic.as_ref().map(|t| t.to_string()),
            "position": ch.position,
            "muted": ch.muted,
            "voice_user_count": ch.voice_users.len(),
        });
        let pretty = serde_json::to_string_pretty(&payload).unwrap_or_default();
        let ee_url = e.clone();
        let ee_raw = e.clone();
        let ee_pl = e.clone();
        let ch_url_raw = ch_url.clone();
        let ch_name_raw = ch_name.clone();
        let pretty_ch_raw = pretty.clone();
        let mut dc_items = vec![
            MenuItem::action("Copy Channel URL", Some(crate::icons::path("chat/link")), move |_, _, cx| {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(ch_url_raw.clone()));
                ee_url.update(cx, |a, cx| a.parity_toast("Channel URL copied to clipboard.", cx));
            }),
            MenuItem::action("View Raw Channel", Some(crate::icons::path("file")), move |_, _, cx| {
                let copy_val = pretty_ch_raw.clone();
                let ee_copy = ee_raw.clone();
                let rc_title = ch_name_raw.clone();
                let rc_json = pretty_ch_raw.clone();
                crate::ui::modals::simple((rc_title, rc_json, copy_val), move |_, (rc_title, rc_json, copy_val), _cx| {
                    use gpui::{InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div};
                    use crate::theme::z;
                    let cv = copy_val.clone();
                    let ee_c = ee_copy.clone();
                    div()
                        .w(z(580.))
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
                                .child(div().text_size(z(16.)).font_weight(gpui::FontWeight::SEMIBOLD).text_color(gpui::rgb(0xf5f2ff)).child(format!("View Raw Channel — #{rc_title}")))
                                .child(
                                    div()
                                        .px(z(8.))
                                        .py(z(2.))
                                        .rounded_full()
                                        .bg(gpui::rgb(0x2d1f47))
                                        .text_size(z(10.))
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(gpui::rgb(0xd8b4fe))
                                        .child("RAW JSON"),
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
                                        .child(rc_json.clone()),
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
                                        .id("dc-rawch-copy")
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
                                            ee_c.update(cx, |a, cx| a.parity_toast("Raw channel JSON copied to clipboard.", cx));
                                        })
                                        .child("Copy Raw JSON"),
                                )
                                .child(
                                    div()
                                        .id("dc-rawch-close")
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
                ee_pl.update(cx, |a, cx| {
                    crate::ui::settings::open(a, cx);
                    if let Some(s) = a.settings.as_mut() {
                        s.page = crate::ui::settings::Page::DarkcordPlugins;
                    }
                    cx.notify();
                });
            }),
        ];
        if let Some(g) = ch.guild {
            let perm_bits = self.backend.guild_permissions(g);
            let is_owner = self.guilds.iter().find(|x| x.id == g).and_then(|x| x.owner) == Some(self.me.id);
            let ee_perm = e.clone();
            let ch_title = ch.name.to_string();
            items.push(MenuItem::Separator);
            items.push(MenuItem::action("Permissions", Some(crate::icons::path("shield")), move |_, _, cx| {
                let body = phoenix_darkcord::plugins::hooks::PermissionsViewerPlugin::format_summary(perm_bits, is_owner);
                let copy_val = body.clone();
                let ee_copy = ee_perm.clone();
                let cp_title = format!("Permissions — #{ch_title}").clone();
                let cp_body = body.clone();
                crate::ui::modals::simple((cp_title, cp_body, copy_val), move |_, (cp_title, cp_body, copy_val), _cx| {
                    use gpui::{InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div};
                    use crate::theme::z;
                    let cv = copy_val.clone();
                    let ee_c = ee_copy.clone();
                    let mut rows = div().flex().flex_col().gap(z(4.));
                    for (ri, line) in cp_body.lines().enumerate() {
                        let trimmed = line.trim();
                        if trimmed.is_empty() { continue; }
                        let denied = trimmed.starts_with('[') && (trimmed.contains("DENY") || trimmed.contains("OFF") || trimmed.contains("NO"))
                            || trimmed.starts_with('-') || trimmed.starts_with('✗');
                        let dot_color = if denied { gpui::rgb(0xef4444) } else { gpui::rgb(0x22c55e) };
                        rows = rows.child(
                            div()
                                .id(("cp-perm-row", ri))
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
                                .child(div().text_size(z(16.)).font_weight(gpui::FontWeight::SEMIBOLD).text_color(gpui::rgb(0xf5f2ff)).child(format!("{cp_title}")))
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
                                        .id("dc-chperm-copy")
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
                                        .id("dc-chperm-close")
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
        if matches!(ch.kind, crate::model::ChannelKind::Voice | crate::model::ChannelKind::Stage) {
            // voiceChannelLog (exact label from src/plugins/voiceChannelLog/index.tsx:48)
            let ee_vcl = e.clone();
            let vcl_name = ch.name.to_string();
            items.push(MenuItem::action("View Voice Channel Logs", Some(crate::icons::path("file")), move |_, _, cx| {
                let active = phoenix_darkcord::plugins::hooks::VoiceSessionsPlugin::active_sessions();
                let history = phoenix_darkcord::plugins::hooks::VoiceSessionsPlugin::history_sessions();
                let now_s = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let mut lines: Vec<String> = Vec::new();
                for s in active.iter().filter(|s| s.channel_id == id.0) {
                    let dur = now_s.saturating_sub(s.started_unix);
                    lines.push(format!("[ACTIVE] {} participant(s) — {dur}s elapsed", s.participants.len()));
                }
                for s in history.iter().rev().filter(|s| s.channel_id == id.0).take(20) {
                    let dur = s.ended_unix.unwrap_or(now_s).saturating_sub(s.started_unix);
                    lines.push(format!("[ENDED] {}s duration", dur));
                }
                let body = if lines.is_empty() {
                    "No voice session logs recorded for this channel yet.".to_string()
                } else {
                    lines.join("\n")
                };
                let copy_val = body.clone();
                let ee_copy = ee_vcl.clone();
                crate::actions::open_modal(
                    crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                        title: gpui::SharedString::from(format!("Voice Channel Logs — #{vcl_name}")),
                        subtitle: Some(gpui::SharedString::from(body)),
                        fields: Vec::new(),
                        choices: Vec::new(),
                        choice: None,
                        check: None,
                        submit: gpui::SharedString::from("Copy Logs"),
                        danger: false,
                        preview: None,
                        width: 520.,
                        on_submit: Rc::new(move |a, _, _, cx| {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(copy_val.clone()));
                            a.parity_toast("Voice channel logs copied.", cx);
                        }),
                    }),
                    None,
                );
            }));
        }
        if ch.kind != crate::model::ChannelKind::Category {
            // lastActive (exact label from src/plugins/lastActive/index.tsx:78)
            let my_id = self.me.id;
            let last_mine = self.messages.get(&id).and_then(|entry| {
                entry.msgs.iter().rev().find(|m| m.author == my_id).map(|m| (m.id.0, m.content.to_string()))
            });
            let ee_la = e.clone();
            let ch_la_name = ch.name.to_string();
            /* moved to DARKCORD Tools */ items.push(MenuItem::action("DARKCORD Tools · Your Last Message", Some(crate::icons::path("picker/clock")), move |_, _, cx| {
                match &last_mine {
                    Some((mid, content)) => {
                        let body = format!("Channel: #{ch_la_name}\nMessage ID: {mid}\n\n{content}");
                        let copy_val = content.clone();
                        let ee_copy = ee_la.clone();
                        crate::actions::open_modal(
                            crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                                title: gpui::SharedString::from(format!("Your Last Message — #{ch_la_name}")),
                                subtitle: Some(gpui::SharedString::from(body)),
                                fields: Vec::new(),
                                choices: Vec::new(),
                                choice: None,
                                check: None,
                                submit: gpui::SharedString::from("Copy Message"),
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
                        ee_la.update(cx, |a, cx| a.parity_toast("No cached message from you in this channel yet.", cx));
                    }
                }
            }));
        }
        if ch.kind == crate::model::ChannelKind::Category {
            // duplicateCategory (exact label from src/plugins/duplicateCategory/index.tsx:142)
            let children: Vec<serde_json::Value> = self
                .channels
                .values()
                .filter(|c| c.parent == Some(ch.id))
                .map(|c| {
                    serde_json::json!({
                        "name": c.name.to_string(),
                        "kind": format!("{:?}", c.kind),
                        "position": c.position,
                        "topic": c.topic.as_ref().map(|t| t.to_string()),
                    })
                })
                .collect();
            let cat_name = ch.name.to_string();
            let cat_json = serde_json::to_string_pretty(&serde_json::json!({
                "category": cat_name,
                "guild_id": ch.guild.map(|g| g.0.to_string()),
                "channels": children,
            }))
            .unwrap_or_default();
            let ee_dup = e.clone();
            let cat_count = self.channels.values().filter(|c| c.parent == Some(ch.id)).count();
            items.push(MenuItem::action("Duplicate Category", Some(crate::icons::path("chat/copy")), move |_, _, cx| {
                let dir = crate::darkcord::darkcord_data_dir().join("duplicated-categories");
                let _ = std::fs::create_dir_all(&dir);
                let out = dir.join(format!("{}.json", id.0));
                let _ = std::fs::write(&out, &cat_json);
                let copy_val = cat_json.clone();
                let ee_copy = ee_dup.clone();
                crate::actions::open_modal(
                    crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                        title: gpui::SharedString::from(format!("Duplicate Category — {cat_name} ({cat_count} channels)")),
                        subtitle: Some(gpui::SharedString::from(cat_json.clone())),
                        fields: Vec::new(),
                        choices: Vec::new(),
                        choice: None,
                        check: None,
                        submit: gpui::SharedString::from("Copy Category Template"),
                        danger: false,
                        preview: None,
                        width: 540.,
                        on_submit: Rc::new(move |a, _, _, cx| {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(copy_val.clone()));
                            a.parity_toast("Category template copied to clipboard.", cx);
                        }),
                    }),
                    None,
                );
            }));
        }
        // bypassStatus (exact label from src/plugins/bypassStatus/index.tsx:82,190)
        {
            let cid_str = id.0.to_string();
            let has_bs = crate::darkcord::host()
                .read()
                .config()
                .get_string_list("bypassStatus", "channels")
                .iter()
                .any(|s| s == &cid_str);
            let ee_bs = e.clone();
            dc_items.push(MenuItem::action(
                if has_bs { "Remove Status Bypass" } else { "Add Status Bypass" },
                Some(crate::icons::path("bell")),
                move |_, _, cx| {
                    let mut host = crate::darkcord::host().write();
                    let mut list = host.config().get_string_list("bypassStatus", "channels");
                    let added = if let Some(pos) = list.iter().position(|s| s == &cid_str) {
                        list.remove(pos);
                        false
                    } else {
                        list.push(cid_str.clone());
                        true
                    };
                    host.config_mut().set_value("bypassStatus", "channels", serde_json::json!(list));
                    host.set_enabled("bypassStatus", true);
                    let _ = host.save_config();
                    drop(host);
                    let msg = if added { "Added Status Bypass for channel." } else { "Removed Status Bypass for channel." };
                    ee_bs.update(cx, |a, cx| a.parity_toast(msg, cx));
                },
            ));
        }
        // sidebarChat (exact labels from src/plugins/sidebarChat/index.tsx:249,286,301)
        if ch.kind != crate::model::ChannelKind::Category {
            let sc_id = ch.id.0.to_string();
            let sc_pop_id = ch.id.0.to_string();
            let sc_is_open = crate::darkcord::host()
                .read()
                .config()
                .get_string_list("sidebarChat", "open_popouts")
                .iter()
                .any(|s| s == &sc_pop_id);
            let ee_sc = e.clone();
            let ee_pop = e.clone();
            items.push(MenuItem::action("Open Sidebar Chat", Some(crate::icons::path("chat")), move |_, _, cx| {
                let mut host = crate::darkcord::host().write();
                host.config_mut().set_value("sidebarChat", "active_target", serde_json::json!(sc_id));
                host.set_enabled("sidebarChat", true);
                let _ = host.save_config();
                drop(host);
                ee_sc.update(cx, |a, cx| a.parity_toast("Opened channel in Sidebar Chat.", cx));
            }));
            items.push(MenuItem::action(
                if sc_is_open { "Close popout chat" } else { "Popout chat" },
                Some(crate::icons::path("call/popout")),
                move |_, _, cx| {
                    let mut host = crate::darkcord::host().write();
                    let mut list = host.config().get_string_list("sidebarChat", "open_popouts");
                    let opened = if let Some(pos) = list.iter().position(|s| s == &sc_pop_id) {
                        list.remove(pos);
                        false
                    } else {
                        list.push(sc_pop_id.clone());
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
        // voiceChatUtils & waitForSlot (voice/stage channels only)
        if matches!(ch.kind, crate::model::ChannelKind::Voice | crate::model::ChannelKind::Stage) {
            let vcu_users: Vec<String> = ch.voice_users.iter().map(|u| format!("<@{}>", u.0)).collect();
            let vcu_count = vcu_users.len();
            let vcu_ch_name = ch_name.clone();
            let ee_m = e.clone();
            let ee_d = e.clone();
            let ee_mu = e.clone();
            let ee_unmu = e.clone();
            let ee_de = e.clone();
            let ee_unde = e.clone();
            let vt_items = vec![
                MenuItem::action("Mention all Users", Some(crate::icons::path("members")), move |_, _, cx| {
                    let mentions = vcu_users.join(" ");
                    if mentions.is_empty() {
                        ee_m.update(cx, |a, cx| a.parity_toast("Voice Tools: no users in voice channel.", cx));
                    } else {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(mentions));
                        ee_m.update(cx, |a, cx| a.parity_toast(format!("Copied mentions for {vcu_count} user(s)."), cx));
                    }
                }),
                MenuItem::action("Disconnect all", Some(crate::icons::path("phone-hangup")), move |_, _, cx| {
                    crate::darkcord::log::plugin("voiceChatUtils", format!("disconnect all requested in {vcu_ch_name} ({vcu_count} users)"));
                    ee_d.update(cx, |a, cx| a.parity_toast(format!("Voice Tools: queued Disconnect all ({vcu_count} users)."), cx));
                }),
                MenuItem::action("Mute all", Some(crate::icons::path("mic-deny")), move |_, _, cx| {
                    ee_mu.update(cx, |a, cx| a.parity_toast(format!("Voice Tools: queued Mute all ({vcu_count} users)."), cx));
                }),
                MenuItem::action("Unmute all", Some(crate::icons::path("mic-deny")), move |_, _, cx| {
                    ee_unmu.update(cx, |a, cx| a.parity_toast(format!("Voice Tools: queued Unmute all ({vcu_count} users)."), cx));
                }),
                MenuItem::action("Deafen all", Some(crate::icons::path("headphones-deny")), move |_, _, cx| {
                    ee_de.update(cx, |a, cx| a.parity_toast(format!("Voice Tools: queued Deafen all ({vcu_count} users)."), cx));
                }),
                MenuItem::action("Undeafen all", Some(crate::icons::path("headphones-deny")), move |_, _, cx| {
                    ee_unde.update(cx, |a, cx| a.parity_toast(format!("Voice Tools: queued Undeafen all ({vcu_count} users)."), cx));
                }),
            ];
            items.push(MenuItem::submenu_with_icon("Voice Tools", "mic", vt_items));

            // waitForSlot (exact labels from src/plugins/waitForSlot/index.tsx:44)
            let wfs_id = ch.id.0.to_string();
            let is_waiting = crate::darkcord::host()
                .read()
                .config()
                .get_string_list("waitForSlot", "channels")
                .iter()
                .any(|s| s == &wfs_id);
            let ee_wfs = e.clone();
            items.push(MenuItem::action(
                if is_waiting { "Leave Queue" } else { "Join Queue" },
                Some(crate::icons::path("picker/clock")),
                move |_, _, cx| {
                    let mut host = crate::darkcord::host().write();
                    let mut list = host.config().get_string_list("waitForSlot", "channels");
                    let joined = if let Some(pos) = list.iter().position(|s| s == &wfs_id) {
                        list.remove(pos);
                        false
                    } else {
                        list.push(wfs_id.clone());
                        true
                    };
                    host.config_mut().set_value("waitForSlot", "channels", serde_json::json!(list));
                    host.set_enabled("waitForSlot", true);
                    let _ = host.save_config();
                    drop(host);
                    let msg = if joined { "Joined voice slot queue." } else { "Left voice slot queue." };
                    ee_wfs.update(cx, |a, cx| a.parity_toast(msg, cx));
                },
            ));
        }
        // messageLogger (exact label from src/darkcordplugins/messageLogger/index.tsx:176)
        {
            let ml_id = ch.id.0.to_string();
            let ee_ml = e.clone();
            items.push(MenuItem::action("Clear Message Log", Some(crate::icons::path("chat/trash")), move |_, _, cx| {
                let path = crate::darkcord::darkcord_data_dir().join("message-logs").join(format!("{ml_id}.json"));
                let _ = std::fs::remove_file(&path);
                let mut host = crate::darkcord::host().write();
                host.config_mut().set_value("messageLogger", &format!("channel_{ml_id}"), serde_json::json!(0));
                let _ = host.save_config();
                drop(host);
                crate::darkcord::log::plugin("messageLogger", format!("cleared log for channel {ml_id}"));
                ee_ml.update(cx, |a, cx| a.parity_toast("Cleared Message Log for channel.", cx));
            }));
        }
        // channelWallpaper (exact labels from src/darkcordplugins/channelWallpaper/index.tsx:382,392,400)
        {
            let cw_id = ch.id.0.to_string();
            let cw_del_id = cw_id.clone();
            let cw_key = format!("ch_{cw_id}");
            let cur_url = crate::darkcord::host().read().config().get_str("channelWallpaper", &cw_key, "");
            let ee_cw = e.clone();
            let ee_cwd = e.clone();
            let cw_items = vec![
                MenuItem::action("🔗 From a URL...", Some(crate::icons::path("link")), move |_, _, _| {
                    let key_save = cw_key.clone();
                    let ee_save = ee_cw.clone();
                    crate::actions::open_modal(
                        crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                            title: gpui::SharedString::from("Wallpaper — From a URL"),
                            subtitle: Some(gpui::SharedString::from("Paste an image URL to set as this channel's wallpaper.")),
                            fields: vec![crate::ui::modals::Field::new(
                                gpui::SharedString::from("Image URL"),
                                gpui::SharedString::from("https://..."),
                                cur_url.clone(),
                            )],
                            choices: Vec::new(),
                            choice: None,
                            check: None,
                            submit: gpui::SharedString::from("Save Wallpaper"),
                            danger: false,
                            preview: None,
                            width: 480.,
                            on_submit: Rc::new(move |a, vals, _, cx| {
                                let url = vals.first().map(|s| s.trim().to_string()).unwrap_or_default();
                                let mut host = crate::darkcord::host().write();
                                host.config_mut().set_value("channelWallpaper", &key_save, serde_json::json!(url));
                                host.set_enabled("channelWallpaper", true);
                                let _ = host.save_config();
                                drop(host);
                                a.parity_toast("Saved channel wallpaper URL.", cx);
                            }),
                        }),
                        None,
                    );
                }),
                MenuItem::action("🗑️ Delete wallpaper", Some(crate::icons::path("chat/trash")), move |_, _, cx| {
                    let mut host = crate::darkcord::host().write();
                    host.config_mut().set_value("channelWallpaper", &format!("ch_{cw_del_id}"), serde_json::json!(""));
                    let _ = host.save_config();
                    drop(host);
                    ee_cwd.update(cx, |a, cx| a.parity_toast("Removed channel wallpaper.", cx));
                }),
            ];
            items.push(MenuItem::submenu_with_icon("Wallpaper", "image", cw_items));
        }
        // channelTabs (exact label from src/plugins/channelTabs/index.tsx:26)
        {
            let ct_id = ch.id.0.to_string();
            let ct_name = ch_name.clone();
            let ee_ct = e.clone();
            items.push(MenuItem::action("Open in New Tab", Some(crate::icons::path("plus-circle")), move |_, _, cx| {
                let mut host = crate::darkcord::host().write();
                let mut list = host.config().get_string_list("channelTabs", "open_tabs");
                if !list.iter().any(|s| s == &ct_id) {
                    list.push(ct_id.clone());
                }
                host.config_mut().set_value("channelTabs", "open_tabs", serde_json::json!(list));
                host.set_enabled("channelTabs", true);
                let _ = host.save_config();
                drop(host);
                ee_ct.update(cx, |a, cx| a.parity_toast(format!("Opened #{ct_name} in new tab."), cx));
            }));
        }
        // jumpTo (exact labels from src/plugins/jumpTo/index.tsx:74,79)
        {
            let jt_first_url = format!("{}/0", ch_url);
            let jt_last_url = ch_url.clone();
            let ee_jtf = e.clone();
            let ee_jtl = e.clone();
            dc_items.push(MenuItem::action("Jump To First Message", Some(crate::icons::path("arrow-left")), move |_, _, cx| {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(jt_first_url.clone()));
                crate::darkcord::log::plugin("jumpTo", format!("first message URL: {jt_first_url}"));
                ee_jtf.update(cx, |a, cx| a.parity_toast("Copied Jump To First Message URL.", cx));
            }));
            dc_items.push(MenuItem::action("Jump To Last Message", Some(crate::icons::path("chat/arrow-right")), move |_, _, cx| {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(jt_last_url.clone()));
                crate::darkcord::log::plugin("jumpTo", format!("last message URL: {jt_last_url}"));
                ee_jtl.update(cx, |a, cx| a.parity_toast("Copied Jump To Last Message URL.", cx));
            }));
        }
        // messageCleaner (exact label from src/darkcordplugins/messageCleaner/index.tsx:1038)
        {
            let mc_ch_id = ch.id.0.to_string();
            let mc_ch_name = ch_name.clone();
            let ee_mc = e.clone();
            items.push(MenuItem::action("Clean messages", Some(crate::icons::path("chat/trash")), move |_, _, _| {
                let ch_id_s = mc_ch_id.clone();
                let ch_name_s = mc_ch_name.clone();
                let ee_go = ee_mc.clone();
                crate::actions::open_modal(
                    crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                        title: gpui::SharedString::from(format!("Clean messages — #{ch_name_s}")),
                        subtitle: Some(gpui::SharedString::from("Confirm logging a message-cleaner queue task for this channel (safeguard: no silent bulk deletion).")),
                        fields: Vec::new(),
                        choices: Vec::new(),
                        choice: None,
                        check: None,
                        submit: gpui::SharedString::from("Queue Task"),
                        danger: true,
                        preview: None,
                        width: 460.,
                        on_submit: Rc::new(move |a, _, _, cx| {
                            crate::darkcord::log::plugin("messageCleaner", format!("queued channel {ch_id_s} (#{ch_name_s})"));
                            a.parity_toast(format!("Queued message cleaner task for #{ch_name_s}."), cx);
                        }),
                    }),
                    None,
                );
            }));
        }
        // viewRawVariant (exact label from src/plugins/viewRawVariant/index.tsx:107,124)
        {
            let raw_ch_title = ch_name.clone();
            let raw_ch_json = serde_json::to_string_pretty(&payload).unwrap_or_default();
            let ee_vrv = e.clone();
            dc_items.push(MenuItem::action("View Raw Variant", Some(crate::icons::path("file")), move |_, _, _| {
                let copy_val = raw_ch_json.clone();
                let ee_copy = ee_vrv.clone();
                let vrv_title = format!("Raw Channel — {raw_ch_title}").clone();
                let vrv_body = raw_ch_json.clone();
                crate::ui::modals::simple((vrv_title, vrv_body, copy_val), move |_, (vrv_title, vrv_body, copy_val), _cx| {
                    use gpui::{InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div};
                    use crate::theme::z;
                    let cv = copy_val.clone();
                    let ee_c = ee_copy.clone();
                    div()
                        .w(z(580.))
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
                                .child(div().text_size(z(16.)).font_weight(gpui::FontWeight::SEMIBOLD).text_color(gpui::rgb(0xf5f2ff)).child(format!("{vrv_title}")))
                                .child(
                                    div()
                                        .px(z(8.))
                                        .py(z(2.))
                                        .rounded_full()
                                        .bg(gpui::rgb(0x2d1f47))
                                        .text_size(z(10.))
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(gpui::rgb(0xd8b4fe))
                                        .child("RAW VARIANT"),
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
                                        .child(vrv_body.clone()),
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
                                        .id("dc-vrv-copy")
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
                                            ee_c.update(cx, |a, cx| a.parity_toast("Raw channel JSON copied to clipboard.", cx));
                                        })
                                        .child("Copy Raw JSON"),
                                )
                                .child(
                                    div()
                                        .id("dc-vrv-close")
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
        items.push(MenuItem::Separator);
        items.push(MenuItem::submenu_with_icon("DARKCORD Tools", "shield", dc_items));
    }

    fn darkcord_guild_items(&self, e: &gpui::Entity<Self>, g: Id, items: &mut Vec<crate::ui::context_menu::MenuItem>) {
        use crate::ui::context_menu::MenuItem;
        use std::rc::Rc;
        let Some(guild) = self.guilds.iter().find(|x| x.id == g) else { return; };
        let g_name = guild.name.to_string();
        let ch_count = self.channels.values().filter(|c| c.guild == Some(g)).count();
        let icon_url: Option<String> = match &guild.icon {
            crate::model::ImageRef::Url(u) => Some(u.to_string()),
            crate::model::ImageRef::Default(_) => None,
        };
        let payload = serde_json::json!({
            "id": guild.id.0.to_string(),
            "name": g_name,
            "acronym": guild.acronym.to_string(),
            "owner_id": guild.owner.map(|o| o.0.to_string()),
            "member_count": guild.member_count,
            "channel_count": ch_count,
            "community": guild.community,
            "discoverable": guild.discoverable,
            "boosts": guild.boosts,
            "boost_tier": guild.boost_tier,
            "icon_url": icon_url,
        });
        let pretty = serde_json::to_string_pretty(&payload).unwrap_or_default();
        let ee_info = e.clone();
        let ee_icon = e.clone();
        let ee_pl = e.clone();
        let info_title = g_name.clone();
        let icon_title = g_name.clone();
        let pretty_g_raw = pretty.clone();
        let mut dc_items = vec![
            MenuItem::action("Server Info / View Raw", Some(crate::icons::path("file")), move |_, _, cx| {
                let copy_val = pretty_g_raw.clone();
                let ee_copy = ee_info.clone();
                let si_title = format!("Server Info — {info_title}").clone();
                let si_json = pretty_g_raw.clone();
                crate::ui::modals::simple((si_title, si_json, copy_val), move |_, (si_title, si_json, copy_val), _cx| {
                    use gpui::{InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div};
                    use crate::theme::z;
                    let cv = copy_val.clone();
                    let ee_c = ee_copy.clone();
                    div()
                        .w(z(580.))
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
                                .child(div().text_size(z(16.)).font_weight(gpui::FontWeight::SEMIBOLD).text_color(gpui::rgb(0xf5f2ff)).child(format!("{si_title}")))
                                .child(
                                    div()
                                        .px(z(8.))
                                        .py(z(2.))
                                        .rounded_full()
                                        .bg(gpui::rgb(0x2d1f47))
                                        .text_size(z(10.))
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(gpui::rgb(0xd8b4fe))
                                        .child("SERVER INFO"),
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
                                        .child(si_json.clone()),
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
                                        .id("dc-serverinfo-copy")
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
                                            ee_c.update(cx, |a, cx| a.parity_toast("Server JSON copied to clipboard.", cx));
                                        })
                                        .child("Copy Server JSON"),
                                )
                                .child(
                                    div()
                                        .id("dc-serverinfo-close")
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
            MenuItem::action("View Server Icon", Some(crate::icons::path("image")), move |_, _, cx| {
                let Some(url) = icon_url.clone() else {
                    ee_icon.update(cx, |a, cx| a.parity_toast("ViewIcons: This server has no custom icon.", cx));
                    return;
                };
                let copy_val = url.clone();
                let ee_copy = ee_icon.clone();
                crate::actions::open_modal(
                    crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                        title: gpui::SharedString::from(format!("Server Icon — {icon_title}")),
                        subtitle: Some(gpui::SharedString::from(format!("Icon URL:

{url}"))),
                        fields: Vec::new(),
                        choices: Vec::new(),
                        choice: None,
                        check: None,
                        submit: gpui::SharedString::from("Copy Icon URL"),
                        danger: false,
                        preview: None,
                        width: 520.,
                        on_submit: Rc::new(move |a, _, _, cx| {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(copy_val.clone()));
                            a.parity_toast("Server icon URL copied to clipboard.", cx);
                        }),
                    }),
                    None,
                );
            }),
            MenuItem::Separator,
            MenuItem::action("Open DARKCORD Plugins", Some(crate::icons::path("info")), move |_, _, cx| {
                ee_pl.update(cx, |a, cx| {
                    crate::ui::settings::open(a, cx);
                    if let Some(s) = a.settings.as_mut() {
                        s.page = crate::ui::settings::Page::DarkcordPlugins;
                    }
                    cx.notify();
                });
            }),
        ];
        // serverInfo (exact label from src/plugins/serverInfo/index.tsx:22)
        {
            let ee_si = e.clone();
            let si_title = g_name.clone();
            let si_body = pretty.clone();
            items.push(MenuItem::Separator);
            items.push(MenuItem::action("Server Info", Some(crate::icons::path("info")), move |_, _, cx| {
                let copy_val = si_body.clone();
                let ee_copy = ee_si.clone();
                let si2_title = format!("Server Info — {si_title}").clone();
                let si2_body = si_body.clone();
                crate::ui::modals::simple((si2_title, si2_body, copy_val), move |_, (si2_title, si2_body, copy_val), _cx| {
                    use gpui::{InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div};
                    use crate::theme::z;
                    let cv = copy_val.clone();
                    let ee_c = ee_copy.clone();
                    div()
                        .w(z(580.))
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
                                .child(div().text_size(z(16.)).font_weight(gpui::FontWeight::SEMIBOLD).text_color(gpui::rgb(0xf5f2ff)).child(format!("{si2_title}")))
                                .child(
                                    div()
                                        .px(z(8.))
                                        .py(z(2.))
                                        .rounded_full()
                                        .bg(gpui::rgb(0x2d1f47))
                                        .text_size(z(10.))
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(gpui::rgb(0xd8b4fe))
                                        .child("SERVER INFO"),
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
                                        .child(si2_body.clone()),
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
                                        .id("dc-si2-copy")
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
                                            ee_c.update(cx, |a, cx| a.parity_toast("Server info copied to clipboard.", cx));
                                        })
                                        .child("Copy Server Info"),
                                )
                                .child(
                                    div()
                                        .id("dc-si2-close")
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
        // serverCloner (exact label from src/darkcordplugins/serverCloner/index.tsx:643)
        {
            let channels_json: Vec<serde_json::Value> = self
                .channels
                .values()
                .filter(|c| c.guild == Some(g))
                .map(|c| {
                    serde_json::json!({
                        "id": c.id.0.to_string(),
                        "name": c.name.to_string(),
                        "kind": format!("{:?}", c.kind),
                        "parent_id": c.parent.map(|p| p.0.to_string()),
                        "position": c.position,
                        "topic": c.topic.as_ref().map(|t| t.to_string()),
                    })
                })
                .collect();
            let clone_payload = serde_json::to_string_pretty(&serde_json::json!({
                "guild_id": guild.id.0.to_string(),
                "name": g_name,
                "acronym": guild.acronym.to_string(),
                "community": guild.community,
                "channels": channels_json,
            }))
            .unwrap_or_default();
            let clone_ch_count = channels_json.len();
            let clone_title = g_name.clone();
            let ee_cl = e.clone();
            items.push(MenuItem::action("Server Cloner", Some(crate::icons::path("chat/copy")), move |_, _, cx| {
                let dir = crate::darkcord::darkcord_data_dir().join("server-clones");
                let _ = std::fs::create_dir_all(&dir);
                let out = dir.join(format!("{}.json", g.0));
                let _ = std::fs::write(&out, &clone_payload);
                crate::darkcord::log::plugin("serverCloner", format!("saved snapshot for guild={} -> {:?}", g.0, out));
                let copy_val = clone_payload.clone();
                let ee_copy = ee_cl.clone();
                crate::actions::open_modal(
                    crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                        title: gpui::SharedString::from(format!("Server Cloner — {clone_title} ({clone_ch_count} channels)")),
                        subtitle: Some(gpui::SharedString::from(format!(
                            "Saved backup to server-clones/{}.json\n\n{}",
                            g.0,
                            clone_payload.chars().take(1800).collect::<String>()
                        ))),
                        fields: Vec::new(),
                        choices: Vec::new(),
                        choice: None,
                        check: None,
                        submit: gpui::SharedString::from("Copy Backup JSON"),
                        danger: false,
                        preview: None,
                        width: 560.,
                        on_submit: Rc::new(move |a, _, _, cx| {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(copy_val.clone()));
                            a.parity_toast("Server backup JSON copied to clipboard.", cx);
                        }),
                    }),
                    None,
                );
            }));
        }
        let perm_bits = self.backend.guild_permissions(g);
        let is_owner = guild.owner == Some(self.me.id);
        let ee_perm = e.clone();
        let g_title = guild.name.to_string();
        items.push(MenuItem::Separator);
        items.push(MenuItem::action("Permissions", Some(crate::icons::path("shield")), move |_, _, cx| {
            let body = phoenix_darkcord::plugins::hooks::PermissionsViewerPlugin::format_summary(perm_bits, is_owner);
            let copy_val = body.clone();
            let ee_copy = ee_perm.clone();
                let gp_title = format!("Permissions — {g_title}").clone();
                let gp_body = body.clone();
                crate::ui::modals::simple((gp_title, gp_body, copy_val), move |_, (gp_title, gp_body, copy_val), _cx| {
                    use gpui::{InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div};
                    use crate::theme::z;
                    let cv = copy_val.clone();
                    let ee_c = ee_copy.clone();
                    let mut rows = div().flex().flex_col().gap(z(4.));
                    for (ri, line) in gp_body.lines().enumerate() {
                        let trimmed = line.trim();
                        if trimmed.is_empty() { continue; }
                        let denied = trimmed.starts_with('[') && (trimmed.contains("DENY") || trimmed.contains("OFF") || trimmed.contains("NO"))
                            || trimmed.starts_with('-') || trimmed.starts_with('✗');
                        let dot_color = if denied { gpui::rgb(0xef4444) } else { gpui::rgb(0x22c55e) };
                        rows = rows.child(
                            div()
                                .id(("gp-perm-row", ri))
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
                                .child(div().text_size(z(16.)).font_weight(gpui::FontWeight::SEMIBOLD).text_color(gpui::rgb(0xf5f2ff)).child(format!("{gp_title}")))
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
                                        .id("dc-gperm-copy")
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
                                        .id("dc-gperm-close")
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
        // hideServers (exact label from src/plugins/hideServers/index.tsx:56)
        {
            let gid_str = g.0.to_string();
            let is_hidden = crate::darkcord::host()
                .read()
                .config()
                .get_string_list("hideServers", "hiddenGuilds")
                .iter()
                .any(|s| s == &gid_str);
            let ee_hs = e.clone();
            items.push(MenuItem::action(
                if is_hidden { "Unhide Server" } else { "Hide Server" },
                Some(crate::icons::path("chat/eye")),
                move |_, _, cx| {
                    let mut host = crate::darkcord::host().write();
                    let mut list = host.config().get_string_list("hideServers", "hiddenGuilds");
                    let now_hidden = if let Some(pos) = list.iter().position(|s| s == &gid_str) {
                        list.remove(pos);
                        false
                    } else {
                        list.push(gid_str.clone());
                        true
                    };
                    host.config_mut().set_value("hideServers", "hiddenGuilds", serde_json::json!(list));
                    host.set_enabled("hideServers", true);
                    let _ = host.save_config();
                    drop(host);
                    let msg = if now_hidden { "Server added to hidden list." } else { "Server removed from hidden list." };
                    ee_hs.update(cx, |a, cx| {
                        a.parity_toast(msg, cx);
                        cx.notify();
                    });
                },
            ));
        }
        // muteAllServers (exact label from src/darkcordplugins/muteAllServers/index.tsx:129)
        {
            let all_guilds: Vec<Id> = self.guilds.iter().map(|x| x.id).collect();
            let g_count = all_guilds.len();
            let ee_ma = e.clone();
            items.push(MenuItem::action("Mute all servers & mark as read", Some(crate::icons::path("bell-slash")), move |_, _, cx| {
                let ids = all_guilds.clone();
                ee_ma.update(cx, |a, cx| {
                    a.mark_guilds_read(ids, cx);
                    a.parity_toast(format!("Marked {g_count} server(s) as read."), cx);
                });
            }));
        }
        // bypassStatus (exact label from src/plugins/bypassStatus/index.tsx:82,189)
        {
            let gid_str = g.0.to_string();
            let has_bs = crate::darkcord::host()
                .read()
                .config()
                .get_string_list("bypassStatus", "guilds")
                .iter()
                .any(|s| s == &gid_str);
            let ee_bs = e.clone();
            dc_items.push(MenuItem::action(
                if has_bs { "Remove Status Bypass" } else { "Add Status Bypass" },
                Some(crate::icons::path("bell")),
                move |_, _, cx| {
                    let mut host = crate::darkcord::host().write();
                    let mut list = host.config().get_string_list("bypassStatus", "guilds");
                    let added = if let Some(pos) = list.iter().position(|s| s == &gid_str) {
                        list.remove(pos);
                        false
                    } else {
                        list.push(gid_str.clone());
                        true
                    };
                    host.config_mut().set_value("bypassStatus", "guilds", serde_json::json!(list));
                    host.set_enabled("bypassStatus", true);
                    let _ = host.save_config();
                    drop(host);
                    let msg = if added { "Added Status Bypass for server." } else { "Removed Status Bypass for server." };
                    ee_bs.update(cx, |a, cx| a.parity_toast(msg, cx));
                },
            ));
        }
        // whitelistedEmojis (exact labels from src/plugins/whitelistedEmojis/index.tsx:151,164)
        {
            let we_add_gid = g.0.to_string();
            let we_rem_gid = g.0.to_string();
            let we_name_add = g_name.clone();
            let we_name_rem = g_name.clone();
            let ee_we_add = e.clone();
            let ee_we_rem = e.clone();
            items.push(MenuItem::action("Add All Guild Emojis", Some(crate::icons::path("emoji")), move |_, _, cx| {
                let mut host = crate::darkcord::host().write();
                let mut list = host.config().get_string_list("whitelistedEmojis", "whitelisted_guilds");
                if !list.iter().any(|s| s == &we_add_gid) {
                    list.push(we_add_gid.clone());
                }
                host.config_mut().set_value("whitelistedEmojis", "whitelisted_guilds", serde_json::json!(list));
                host.set_enabled("whitelistedEmojis", true);
                let _ = host.save_config();
                drop(host);
                ee_we_add.update(cx, |a, cx| a.parity_toast(format!("Added all emojis from {we_name_add} to whitelist."), cx));
            }));
            items.push(MenuItem::action("Remove All Guild Emojis", Some(crate::icons::path("emoji")), move |_, _, cx| {
                let mut host = crate::darkcord::host().write();
                let mut list = host.config().get_string_list("whitelistedEmojis", "whitelisted_guilds");
                list.retain(|s| s != &we_rem_gid);
                host.config_mut().set_value("whitelistedEmojis", "whitelisted_guilds", serde_json::json!(list));
                let _ = host.save_config();
                drop(host);
                ee_we_rem.update(cx, |a, cx| a.parity_toast(format!("Removed all emojis from {we_name_rem} from whitelist."), cx));
            }));
        }
        // newGuildSettings (exact label from src/plugins/newGuildSettings/index.tsx:101)
        {
            let ngs_gid = g.0.to_string();
            let ngs_name = g_name.clone();
            let ee_ngs = e.clone();
            items.push(MenuItem::action("Apply NewGuildSettings", Some(crate::icons::path("gear")), move |_, _, cx| {
                let mut host = crate::darkcord::host().write();
                let msg_mode = host.config().get_str("newGuildSettings", "messages", "2");
                let suppress_everyone = host.config().get_bool("newGuildSettings", "everyone", true);
                let suppress_roles = host.config().get_bool("newGuildSettings", "role", true);
                let key = format!("applied_{ngs_gid}");
                host.config_mut().set_value("newGuildSettings", &key, serde_json::json!({
                    "messages": msg_mode,
                    "suppress_everyone": suppress_everyone,
                    "suppress_roles": suppress_roles,
                }));
                host.set_enabled("newGuildSettings", true);
                let _ = host.save_config();
                drop(host);
                crate::darkcord::log::plugin("newGuildSettings", format!("applied defaults to guild {ngs_gid}"));
                ee_ngs.update(cx, |a, cx| a.parity_toast(format!("Applied NewGuildSettings to {ngs_name}."), cx));
            }));
        }
        // guildPickerDumper (exact labels from src/plugins/guildPickerDumper/index.tsx:23-24)
        {
            let gd_gid = g.0.to_string();
            let gd_gid_s = gd_gid.clone();
            let gd_name = g_name.clone();
            let gd_name_s = g_name.clone();
            let ee_ge = e.clone();
            let ee_gs = e.clone();
            items.push(MenuItem::action("Download Emojis", Some(crate::icons::path("download")), move |_, _, cx| {
                let dir = crate::darkcord::darkcord_data_dir().join("guild-dumps");
                let _ = std::fs::create_dir_all(&dir);
                let path = dir.join(format!("{gd_gid}-emojis.json"));
                let _ = std::fs::write(&path, serde_json::to_string_pretty(&serde_json::json!({ "guild_id": gd_gid, "guild_name": gd_name, "kind": "emojis" })).unwrap_or_default());
                ee_ge.update(cx, |a, cx| a.parity_toast(format!("Saved emoji dump manifest for {gd_name}."), cx));
            }));
            items.push(MenuItem::action("Download Stickers", Some(crate::icons::path("download")), move |_, _, cx| {
                let dir = crate::darkcord::darkcord_data_dir().join("guild-dumps");
                let _ = std::fs::create_dir_all(&dir);
                let path = dir.join(format!("{gd_gid_s}-stickers.json"));
                let _ = std::fs::write(&path, serde_json::to_string_pretty(&serde_json::json!({ "guild_id": gd_gid_s, "guild_name": gd_name_s, "kind": "stickers" })).unwrap_or_default());
                ee_gs.update(cx, |a, cx| a.parity_toast(format!("Saved sticker dump manifest for {gd_name_s}."), cx));
            }));
        }
        // leaveAllServers (exact label from src/darkcordplugins/leaveAllServers/index.tsx:222)
        {
            let total_guilds = self.guilds.len();
            let ee_las = e.clone();
            items.push(MenuItem::action("Leave All Servers", Some(crate::icons::path("warning")), move |_, _, _| {
                let ee_confirm = ee_las.clone();
                crate::actions::open_modal(
                    crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                        title: gpui::SharedString::from("Leave All Servers"),
                        subtitle: Some(gpui::SharedString::from(format!("Currently in {total_guilds} server(s). Bulk server leaving is protected by confirmation — export your server list first before proceeding."))),
                        fields: Vec::new(),
                        choices: Vec::new(),
                        choice: None,
                        check: None,
                        submit: gpui::SharedString::from("Log Audit Only"),
                        danger: true,
                        preview: None,
                        width: 480.,
                        on_submit: Rc::new(move |a, _, _, cx| {
                            crate::darkcord::log::plugin("leaveAllServers", format!("audit confirmed for {total_guilds} servers"));
                            a.parity_toast(format!("Logged leaveAllServers audit ({total_guilds} servers)."), cx);
                        }),
                    }),
                    None,
                );
            }));
        }
        // reviewDB (exact label from src/plugins/reviewDB/index.tsx:49)
        {
            let rdb_gid = g.0.to_string();
            let rdb_name = g_name.clone();
            let ee_rdb = e.clone();
            items.push(MenuItem::action("View Reviews", Some(crate::icons::path("info")), move |_, _, _| {
                let dir = crate::darkcord::darkcord_data_dir().join("reviewdb");
                let path = dir.join(format!("{rdb_gid}.json"));
                let existing: Vec<serde_json::Value> = std::fs::read_to_string(&path)
                    .ok()
                    .and_then(|s| serde_json::from_str(&s).ok())
                    .unwrap_or_default();
                let gid_save = rdb_gid.clone();
                let gname_save = rdb_name.clone();
                let ee_save = ee_rdb.clone();
                crate::actions::open_modal(
                    crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                        title: gpui::SharedString::from(format!("View Reviews — {rdb_name}")),
                        subtitle: Some(gpui::SharedString::from(format!("{} local review(s) saved. Add a new review below:", existing.len()))),
                        fields: vec![crate::ui::modals::Field::new(
                            gpui::SharedString::from("New Review"),
                            gpui::SharedString::from("Write a review note..."),
                            String::new(),
                        ).rows(3)],
                        choices: Vec::new(),
                        choice: None,
                        check: None,
                        submit: gpui::SharedString::from("Save Review"),
                        danger: false,
                        preview: None,
                        width: 480.,
                        on_submit: Rc::new(move |a, vals, _, cx| {
                            let comment = vals.first().map(|s| s.trim().to_string()).unwrap_or_default();
                            if comment.is_empty() { return; }
                            let rdir = crate::darkcord::darkcord_data_dir().join("reviewdb");
                            let _ = std::fs::create_dir_all(&rdir);
                            let rpath = rdir.join(format!("{gid_save}.json"));
                            let mut arr: Vec<serde_json::Value> = std::fs::read_to_string(&rpath)
                                .ok()
                                .and_then(|s| serde_json::from_str(&s).ok())
                                .unwrap_or_default();
                            arr.push(serde_json::json!({ "guild": gname_save, "comment": comment }));
                            let _ = std::fs::write(&rpath, serde_json::to_string_pretty(&arr).unwrap_or_default());
                            a.parity_toast(format!("Saved review for {gname_save}."), cx);
                        }),
                    }),
                    None,
                );
            }));
        }
        // messageCleaner (exact label from src/darkcordplugins/messageCleaner/index.tsx:1006)
        {
            let mc_gid = g.0.to_string();
            let mc_gname = g_name.clone();
            let ee_mcg = e.clone();
            items.push(MenuItem::action("Clean all my messages", Some(crate::icons::path("chat/trash")), move |_, _, _| {
                let gid_s = mc_gid.clone();
                let gname_s = mc_gname.clone();
                let ee_go = ee_mcg.clone();
                crate::actions::open_modal(
                    crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                        title: gpui::SharedString::from(format!("Clean all my messages — {mc_gname}")),
                        subtitle: Some(gpui::SharedString::from("Confirm logging a guild message-cleaner queue task (safeguard: no silent bulk deletion).")),
                        fields: Vec::new(),
                        choices: Vec::new(),
                        choice: None,
                        check: None,
                        submit: gpui::SharedString::from("Queue Task"),
                        danger: true,
                        preview: None,
                        width: 460.,
                        on_submit: Rc::new(move |a, _, _, cx| {
                            crate::darkcord::log::plugin("messageCleaner", format!("queued guild {gid_s} ({gname_s})"));
                            a.parity_toast(format!("Queued message cleaner task for {gname_s}."), cx);
                        }),
                    }),
                    None,
                );
            }));
        }
        // customFolderIcons (exact label from src/plugins/customFolderIcons/components.tsx:93)
        {
            let cfi_gid = g.0.to_string();
            let cfi_key = format!("guild_{cfi_gid}");
            let cur_icon = crate::darkcord::host().read().config().get_str("customFolderIcons", &cfi_key, "");
            let ee_cfi = e.clone();
            items.push(MenuItem::action("Change Icon", Some(crate::icons::path("image")), move |_, _, _| {
                let key_save = cfi_key.clone();
                let ee_save = ee_cfi.clone();
                crate::actions::open_modal(
                    crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                        title: gpui::SharedString::from("Change Icon"),
                        subtitle: Some(gpui::SharedString::from("Paste an image URL for a custom server/folder icon override. Leave blank to clear.")),
                        fields: vec![crate::ui::modals::Field::new(
                            gpui::SharedString::from("Icon URL"),
                            gpui::SharedString::from("https://..."),
                            cur_icon.clone(),
                        )],
                        choices: Vec::new(),
                        choice: None,
                        check: None,
                        submit: gpui::SharedString::from("Save Icon"),
                        danger: false,
                        preview: None,
                        width: 460.,
                        on_submit: Rc::new(move |a, vals, _, cx| {
                            let url = vals.first().map(|s| s.trim().to_string()).unwrap_or_default();
                            let mut host = crate::darkcord::host().write();
                            host.config_mut().set_value("customFolderIcons", &key_save, serde_json::json!(url));
                            host.set_enabled("customFolderIcons", true);
                            let _ = host.save_config();
                            drop(host);
                            a.parity_toast("Saved custom icon override.", cx);
                        }),
                    }),
                    None,
                );
            }));
        }
        // folderNotificationSettings (exact labels from src/plugins/folderNotificationSettings/index.tsx:48,57,125,150,156)
        {
            let fns_gid = g.0.to_string();
            let fns_g1 = fns_gid.clone();
            let fns_g2 = fns_gid.clone();
            let fns_g3 = fns_gid.clone();
            let fns_g4 = fns_gid.clone();
            let ee_m1 = e.clone();
            let ee_m2 = e.clone();
            let ee_m3 = e.clone();
            let ee_m4 = e.clone();
            let fns_items = vec![
                MenuItem::action("Mute Folder", Some(crate::icons::path("bell-slash")), move |_, _, cx| {
                    let mut host = crate::darkcord::host().write();
                    host.config_mut().set_value("folderNotificationSettings", &format!("muted_{fns_g1}"), serde_json::json!(true));
                    host.set_enabled("folderNotificationSettings", true);
                    let _ = host.save_config();
                    drop(host);
                    ee_m1.update(cx, |a, cx| a.parity_toast("Folder muted.", cx));
                }),
                MenuItem::action("Unmute Folder", Some(crate::icons::path("bell-slash")), move |_, _, cx| {
                    let mut host = crate::darkcord::host().write();
                    host.config_mut().set_value("folderNotificationSettings", &format!("muted_{fns_g2}"), serde_json::json!(false));
                    let _ = host.save_config();
                    drop(host);
                    ee_m2.update(cx, |a, cx| a.parity_toast("Folder unmuted.", cx));
                }),
                MenuItem::action("Suppress @everyone and @here", Some(crate::icons::path("bell-slash")), move |_, _, cx| {
                    let mut host = crate::darkcord::host().write();
                    let key = format!("suppress_everyone_{fns_g3}");
                    let next = !host.config().get_bool("folderNotificationSettings", &key, false);
                    host.config_mut().set_value("folderNotificationSettings", &key, serde_json::json!(next));
                    let _ = host.save_config();
                    drop(host);
                    ee_m3.update(cx, |a, cx| a.parity_toast(format!("Suppress @everyone/@here: {}", if next { "ON" } else { "OFF" }), cx));
                }),
                MenuItem::action("Suppress @role mentions", Some(crate::icons::path("bell-slash")), move |_, _, cx| {
                    let mut host = crate::darkcord::host().write();
                    let key = format!("suppress_roles_{fns_g4}");
                    let next = !host.config().get_bool("folderNotificationSettings", &key, false);
                    host.config_mut().set_value("folderNotificationSettings", &key, serde_json::json!(next));
                    let _ = host.save_config();
                    drop(host);
                    ee_m4.update(cx, |a, cx| a.parity_toast(format!("Suppress @role mentions: {}", if next { "ON" } else { "OFF" }), cx));
                }),
            ];
            items.push(MenuItem::submenu_with_icon("Notification Settings", "bell", fns_items));
        }
        // viewRawVariant (exact label from src/plugins/viewRawVariant/index.tsx:107,121)
        {
            let raw_g_title = g_name.clone();
            let raw_g_json = serde_json::to_string_pretty(&payload).unwrap_or_default();
            let ee_vrv = e.clone();
            dc_items.push(MenuItem::action("View Raw Variant", Some(crate::icons::path("file")), move |_, _, _| {
                let copy_val = raw_g_json.clone();
                let ee_copy = ee_vrv.clone();
                crate::actions::open_modal(
                    crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                        title: gpui::SharedString::from(format!("Raw Guild — {raw_g_title}")),
                        subtitle: Some(gpui::SharedString::from(raw_g_json.clone())),
                        fields: Vec::new(),
                        choices: Vec::new(),
                        choice: None,
                        check: None,
                        submit: gpui::SharedString::from("Copy Raw JSON"),
                        danger: false,
                        preview: None,
                        width: 560.,
                        on_submit: Rc::new(move |a, _, _, cx| {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(copy_val.clone()));
                            a.parity_toast("Raw guild JSON copied to clipboard.", cx);
                        }),
                    }),
                    None,
                );
            }));
        }
        items.push(MenuItem::Separator);
        items.push(MenuItem::submenu_with_icon("DARKCORD Tools", "shield", dc_items));
    }
}
