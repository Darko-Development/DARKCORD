use phoenix_chat_ui::history::HistoryHost as _;
use super::*;

impl PhoenixApp {
    pub fn submit_login(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.login_with_undelete(false, window, cx)
    }

    pub fn restore_account(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.login_with_undelete(true, window, cx)
    }

    pub fn return_to_login(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.login.account = None;
        self.login.email.update(cx, |s, cx| s.set_value("", window, cx));
        self.login.password.update(cx, |s, cx| s.set_value("", window, cx));
        self.login.error = None;
        cx.notify();
    }

    pub(crate) fn login_with_undelete(&mut self, undelete: bool, _window: &mut Window, cx: &mut Context<Self>) {
        if self.login.busy {
            return;
        }
        if self.login.mfa_step && !self.login.with_token {
            return crate::auth::submit_mfa(self, cx);
        }
        if self.login.with_token && self.login.token.read(cx).value().trim().is_empty() {
            self.login.error = Some(crate::t!("login.required"));
            cx.notify();
            return;
        }
        let creds = if self.login.with_token {
            Credentials::Token(self.login.token.read(cx).value().to_string())
        } else {
            Credentials::Password {
                login: self.login.email.read(cx).value().to_string(),
                password: self.login.password.read(cx).value().to_string(),
                undelete,
            }
        };
        self.login.busy = true;
        self.login.error = None;
        cx.notify();
        let fut = self.backend.login(creds);
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |this, cx| {
                this.login.busy = false;
                match res {
                    Ok(ready) => {
                        this.login.mfa_step = false;
                        this.login.account = None;
                        this.apply_ready(ready, cx)
                    }
                    Err(_) if this.backend.needs_mfa() => {
                        this.login.account = None;
                        crate::auth::start_mfa(this, cx)
                    }
                    Err(e) => match e.account_status() {
                        Some(status) => {
                            if status == crate::backend::AccountStatus::Suspended && this.login_ui.adding {
                                crate::actions::close_modal();
                                crate::ui::modals::add_account::end(this);
                            }
                            let entering = this.login.account != Some(status);
                            this.login.account = Some(status);
                            crate::auth::retry_qr(this, cx);
                            if entering {
                                crate::auth::gate::enter(this, status, cx)
                            }
                        }
                        None => {
                            this.login.account = None;
                            this.login.error = Some(e.user_message().to_owned().into())
                        }
                    },
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn clear_session(&mut self) {
        self.clips.stop();
        self.users.clear();
        self.guilds.clear();
        self.channels.clear();
        self.guild_channels.clear();
        self.dms.clear();
        self.roles.clear();
        crate::app::members::roles_changed();
        self.members.clear();
        self.people.clear();
        self.presences.clear();
        self.messages.clear();
        self.sel.guild = None;
        self.chat.create_thread = None;
        self.sel.channel = None;
        self.sel.last_channel.clear();
        self.nav.scroll_positions.clear();
        self.nav.prefs_loaded = false;
        self.lists.sidebar_rows.clear();
        self.lists.member_rows.clear();
        self.composing.typing.clear();
        self.composing.typing_label = None;
        self.composing.replying_to = None;
        self.composing.editing = None;
        self.vc.voice_channel = None;
        self.vc.voice_taken_elsewhere = None;
        self.switcher = None;
        self.chat = Default::default();
        self.lists.guild_list.reset(0);
        self.lists.sidebar_list.reset(0);
        self.lists.message_list.reset(0);
        self.lists.member_list.reset(0);
    }

    pub fn logout(&mut self, cx: &mut Context<Self>) {
        crate::ui::game_overlay::close(cx);
        crate::ui::search::forget_all(cx);
        self.persist_chat_position();
        let fut = self.backend.logout();
        cx.spawn(async move |_, _| {
            let _ = fut.await;
        })
        .detach();
        self.clear_session();
        self.nav.relationships.clear();
        self.nav.pending_friend_actions.clear();
        self.nav.relationship_revision = self.nav.relationship_revision.wrapping_add(1);
        self.login.mfa_step = false;
        self.login_ui.mfa = Default::default();
        self.login.error = None;
        self.login_ui.logged_out = true;
        self.screen = Screen::Login;
        cx.notify();
    }
}

static REAL_ME_BACKUP: std::sync::LazyLock<
    parking_lot::Mutex<Option<(u64, SharedString, SharedString, crate::model::ImageRef)>>,
> = std::sync::LazyLock::new(|| parking_lot::Mutex::new(None));

fn make_switcher_user(
    id: u64,
    name: SharedString,
    display_name: SharedString,
    avatar: crate::model::ImageRef,
) -> crate::model::User {
    crate::model::User {
        id: crate::model::Id(id),
        name,
        display_name,
        avatar,
        bot: false,
        verified_bot: false,
        tag: None,
        tag_guild: None,
        nameplate: None,
        name_style: None,
        decoration: None,
        flags: 0,
    }
}

impl PhoenixApp {
    pub fn switcher_account_targets(&self) -> Vec<crate::model::User> {
        let mut out = crate::demo_account::targets(self.me.id.0);
        let h = phoenix_darkcord::host().read();
        let cfg = h.config();
        let mut seen: std::collections::HashSet<u64> = out.iter().map(|u| u.id.0).collect();
        seen.insert(self.me.id.0);

        if let Some((real_id, rn, rd, ra)) = REAL_ME_BACKUP.lock().as_ref() {
            if seen.insert(*real_id) {
                out.push(make_switcher_user(*real_id, rn.clone(), rd.clone(), ra.clone()));
            }
        }

        let mut raw_ids = phoenix_darkcord::plugins::hooks::FakeAccountPlugin::switcher_users(cfg);
        for s in cfg.get_string_list("fakeAccount", "switcherIds") {
            if !raw_ids.iter().any(|x| x == &s) {
                raw_ids.push(s);
            }
        }
        for uid_str in raw_ids {
            let Ok(uid) = uid_str.parse::<u64>() else { continue };
            if !seen.insert(uid) {
                continue;
            }
            if let Some(existing) = self.users.get(&crate::model::Id(uid)) {
                out.push(existing.clone());
            } else if let Some((un, dn, av)) = phoenix_darkcord::plugins::hooks::FakeAccountPlugin::get_profile(cfg, uid) {
                let avatar = av
                    .map(|url| crate::model::ImageRef::Url(SharedString::from(url)))
                    .unwrap_or_else(|| crate::model::ImageRef::Default((uid % 5) as u8));
                out.push(make_switcher_user(uid, SharedString::from(un), SharedString::from(dn), avatar));
            } else {
                let name = SharedString::from(format!("User_{}", uid % 10000));
                out.push(make_switcher_user(uid, name.clone(), name, crate::model::ImageRef::Default((uid % 5) as u8)));
            }
        }
        out
    }

    pub fn apply_fake_account(&mut self, uid: u64, cx: &mut Context<Self>) -> bool {
        let profile = {
            let mut host = phoenix_darkcord::host().write();
            let p = phoenix_darkcord::plugins::hooks::FakeAccountPlugin::get_profile(host.config(), uid)
                .or_else(|| {
                    self.users.get(&crate::model::Id(uid)).map(|u| {
                        let av = match &u.avatar {
                            crate::model::ImageRef::Url(url) => Some(url.to_string()),
                            _ => None,
                        };
                        (u.name.to_string(), u.display_name.to_string(), av)
                    })
                });
            if p.is_some() {
                phoenix_darkcord::plugins::hooks::FakeAccountPlugin::set_active_fake_id(host.config_mut(), Some(uid));
                let _ = host.save_config();
            }
            p
        };
        let Some((un, dn, av)) = profile else { return false };
        {
            let mut backup = REAL_ME_BACKUP.lock();
            if backup.is_none() {
                *backup = Some((self.me.id.0, self.me.name.clone(), self.me.display_name.clone(), self.me.avatar.clone()));
            }
        }
        self.me.name = SharedString::from(un);
        self.me.display_name = SharedString::from(dn.clone());
        if let Some(url) = av {
            self.me.avatar = crate::model::ImageRef::Url(SharedString::from(url));
        }
        if let Some(me_entry) = self.users.get_mut(&self.me.id) {
            me_entry.name = self.me.name.clone();
            me_entry.display_name = self.me.display_name.clone();
            me_entry.avatar = self.me.avatar.clone();
        }
        self.parity_toast(format!("Switched local appearance to {dn} (Fake)"), cx);
        cx.notify();
        true
    }

    pub fn restore_fake_account(&mut self, cx: &mut Context<Self>) {
        {
            let mut host = phoenix_darkcord::host().write();
            phoenix_darkcord::plugins::hooks::FakeAccountPlugin::set_active_fake_id(host.config_mut(), None);
            let _ = host.save_config();
        }
        if let Some((_, rn, rd, ra)) = REAL_ME_BACKUP.lock().take() {
            self.me.name = rn;
            self.me.display_name = rd;
            self.me.avatar = ra;
            if let Some(me_entry) = self.users.get_mut(&self.me.id) {
                me_entry.name = self.me.name.clone();
                me_entry.display_name = self.me.display_name.clone();
                me_entry.avatar = self.me.avatar.clone();
            }
        }
        self.parity_toast("Restored real account appearance.", cx);
        cx.notify();
    }

    pub fn switch_account(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some((real_id, ..)) = REAL_ME_BACKUP.lock().as_ref() {
            if *real_id == id {
                self.restore_fake_account(cx);
                return;
            }
        }
        let is_fake = {
            let h = phoenix_darkcord::host().read();
            let c = h.config();
            let id_s = id.to_string();
            phoenix_darkcord::plugins::hooks::FakeAccountPlugin::is_in_switcher(c, id)
                || c.get_string_list("fakeAccount", "switcherIds").iter().any(|x| x == &id_s)
        };
        if is_fake && self.apply_fake_account(id, cx) {
            return;
        }
        if id == self.me.id.0 {
            return;
        }
        if id == crate::demo_account::ID {
            if crate::demo_account::enabled() {
                self.enter_demo(cx);
            }
            return;
        }
        if crate::demo_account::active() {
            if crate::demo_account::parked_id() == Some(id) {
                self.leave_demo(cx);
            }
            return;
        }
        crate::ui::game_overlay::close(cx);
        crate::ui::search::forget_all(cx);
        self.persist_chat_position();
        let fut = self.backend.switch_account(id);
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(ready) => this.apply_ready(ready, cx),
                    Err(e) if e.0 == crate::t!("accounts.switch_failed").as_ref() => {}
                    Err(e) => {
                        this.logout(cx);
                        this.login.error = Some(e.0.into());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn add_account(&mut self, cx: &mut Context<Self>) {
        crate::actions::close_modal();
        self.people.close_overlays();
        self.login.error = None;
        self.login.account = None;
        self.login.mfa_step = false;
        self.login.with_token = false;
        self.login_ui.adding = true;
        self.login_ui.clear_fields = true;
        self.login_ui.qr = crate::auth::QrState::Idle;
        crate::actions::open_modal(crate::ui::modals::Modal::AddAccount, None);
        cx.notify();
    }
}
