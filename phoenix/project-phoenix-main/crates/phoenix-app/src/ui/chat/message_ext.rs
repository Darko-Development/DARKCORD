use crate::ui::chat::state::ChatActionsHost;
use gpui::{AnyElement, Context, Div, Entity, IntoElement, Pixels, Point, SharedString, Stateful, Window};

use super::state::EmojiTarget;
use crate::{
    app::PhoenixApp,
    assets::Icon,
    model::{Id, ImageRef, Message, ThreadRef},
};


pub use phoenix_chat_ui::message_ext::{
    MessageExtHost, burst_pill, edit_box, edit_frame, normal_pill, on_right_click, open_author, open_author_menu, open_user, open_user_menu, reactions, thread_chip, toolbar,
};
pub use phoenix_chat_ui::rich_emoji::{RichEmojiHost, link_icon, new_divider, runs_fg_at};
pub use phoenix_chat_ui::row::thread_spine;
pub use phoenix_chat_ui::toolbar::{CROSSPOSTED, ToolbarButton, ToolbarCaps, toolbar_layout};

impl RichEmojiHost for PhoenixApp {
    fn hovered_pill(msg: crate::model::Id, bi: usize) -> Option<usize> {
        super::mention::hovered_pill(msg, bi)
    }

    fn hover_pill(msg: crate::model::Id, bi: usize, start: usize, part: u64, hovered: bool, window: &mut Window) {
        super::mention::hover_pill(msg, bi, start, part, hovered, window)
    }

    fn pill_runs(runs: &[gpui::TextRun], r: &std::ops::Range<usize>, role: bool) -> Vec<gpui::TextRun> {
        super::mention::pill_runs(runs, r, role)
    }
}

impl MessageExtHost for PhoenixApp {
    fn is_local(msg: &Message) -> bool {
        super::pending::is_local(msg)
    }

    fn can_edit(&self, msg: &Message) -> bool {
        ChatActionsHost::can_edit(self, msg)
    }

    fn bookmarked(&self, msg: Id) -> bool {
        self.parity.inbox.saved.iter().any(|m| m.id == msg)
    }

    fn engagement_section() -> usize {
        crate::ui::modals::server_settings::section_index("menu.gs.engagement")
    }

    fn reaction_a11y(token: &str, count: u32, me: bool, burst: bool) -> SharedString {
        if burst { crate::ui::a11y::super_reaction(token, count, me) } else { crate::ui::a11y::reaction(token, count, me) }
    }

    fn edit_box_probe() -> AnyElement {
        crate::ui::autocomplete::edit_box_probe().into_any_element()
    }

    fn textarea_menu(area: &Entity<gpui_component::input::TextareaState>, window: &mut Window) {
        crate::ui::extra_menus::open_textarea(area, window);
    }

    fn composer_button(id: &'static str, icon: Icon, glyph: f32, hover_bg: bool) -> Stateful<Div> {
        crate::ui::states::composer_button_ext(id, icon, glyph, hover_bg)
    }

    fn thread_author_avatar(&self, thread: Id) -> Option<ImageRef> {
        crate::thread_recent::get(thread).and_then(|r| self.users.get(&r.author).map(|u| u.avatar.clone()))
    }

    fn reaction_access(&self, channel: Id) -> phoenix_chat_ui::message_ext::ReactionAccess {
        let Some(ch) = self.channels.get(&channel).or_else(|| self.nav.find_thread(channel)) else {
            return Default::default();
        };
        let extra = self.nav.extras.get(&channel);
        let private = ch.guild.is_none();
        let system_dm = private && ch.voice_users.len() == 1 && ch.voice_users.first().and_then(|u| self.users.get(u)).is_some_and(crate::model::User::is_system);
        let now = chrono::Utc::now().timestamp();
        let timed_out = ch
            .guild
            .and_then(|g| self.backend.member_timeout_until(g, self.me.id))
            .and_then(|t| chrono::DateTime::parse_from_rfc3339(&t).ok())
            .is_some_and(|t| t.timestamp() > now);
        let parent = self.nav.thread_parent(channel).or(ch.parent);
        phoenix_chat_ui::message_ext::ReactionAccess {
            private,
            system_dm,
            lurking: ch.guild.is_some_and(crate::ui::join_flow::is_lurking),
            timed_out,
            can_add: !extra.is_some_and(|x| x.react_blocked),
            active: !extra.is_some_and(|x| x.thread_archived && x.thread_locked && !x.can_manage_threads),
            media_thread: parent.and_then(|p| self.nav.extras.get(&p)).is_some_and(|x| x.media),
        }
    }

    fn retry_send(&mut self, channel: Id, msg: Id, cx: &mut Context<Self>) {
        PhoenixApp::retry_send(self, channel, msg, cx);
    }

    fn discard_local(&mut self, channel: Id, msg: Id, cx: &mut Context<Self>) {
        PhoenixApp::discard_local(self, channel, msg, cx);
    }

    fn react_with(&mut self, channel: Id, msg: Id, emoji: SharedString, emoji_id: Option<Id>, cx: &mut Context<Self>) {
        ChatActionsHost::react_with(self, channel, msg, emoji, emoji_id, cx);
    }

    fn mark_unread_from(&mut self, channel: Id, msg: Id, cx: &mut Context<Self>) {
        PhoenixApp::mark_unread_from(self, channel, msg, cx);
    }

    fn set_bookmark(&mut self, channel: Id, msg: Id, on: bool, cx: &mut Context<Self>) {
        if on { self.save_message(channel, msg, cx) } else { self.unsave(channel, msg, cx) }
    }

    fn request_pin(&mut self, channel: Id, msg: Id, skip_confirm: bool, cx: &mut Context<Self>) {
        ChatActionsHost::request_pin(self, channel, msg, skip_confirm, cx);
    }

    fn open_create_thread_from(&mut self, channel: Id, msg: Id, window: &mut Window, cx: &mut Context<Self>) {
        PhoenixApp::open_create_thread_from(self, channel, msg, window, cx);
    }

    fn start_reply(&mut self, msg: Id, window: &mut Window, cx: &mut Context<Self>) {
        PhoenixApp::start_reply(self, msg, window, cx);
    }

    fn open_emoji_picker(&mut self, target: EmojiTarget, cx: &mut Context<Self>) {
        PhoenixApp::open_emoji_picker(self, target, cx);
    }

    fn open_thread_link(&mut self, thread: ThreadRef, window: &mut Window, cx: &mut Context<Self>) {
        PhoenixApp::open_thread_link(self, thread, window, cx);
    }

    fn publish(&mut self, channel: Id, msg: Id, cx: &mut Context<Self>) {
        self.blocked_write(crate::actions::guard::GuardedWrite::crosspost(channel.0, msg.0), cx);
    }

    fn request_delete(&mut self, channel: Id, msg: Id, skip_confirm: bool, cx: &mut Context<Self>) {
        PhoenixApp::request_delete(self, channel, msg, skip_confirm, cx);
    }

    fn open_message_menu(&mut self, channel: Id, msg: Id, pos: Point<Pixels>, cx: &mut Context<Self>) {
        PhoenixApp::open_message_menu(self, channel, msg, pos, cx);
    }

    fn cancel_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        ChatActionsHost::cancel_edit(self, window, cx);
    }

    fn save_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        ChatActionsHost::save_edit(self, window, cx);
    }

    fn open_profile(&mut self, user: Id, guild: Option<Id>, pos: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        PhoenixApp::open_profile(self, user, guild, pos, window, cx);
    }

    fn open_profile_beside(&mut self, user: Id, guild: Option<Id>, pos: Point<Pixels>, beside: gpui::Bounds<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        PhoenixApp::open_profile_at(self, user, guild, pos, Some(beside), window, cx);
    }

    fn open_user_menu(user: Id, guild: Option<Id>, pos: Point<Pixels>, window: &mut Window) {
        crate::ui::user_menu::open(user, guild, pos, window);
    }

    fn darkcord_popover_buttons(&self, entity: &Entity<Self>, msg: &phoenix_model::Message) -> Vec<AnyElement> {
        use gpui::{InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div};
        use crate::assets::Icon;
        use crate::theme::{c, generated::idx, tok, z};

        let mid = msg.id.0;
        let ch_id = msg.channel.0;
        let author_id = msg.author.0;
        let content = msg.content.to_string();
        let has_reply = msg.reply_to;
        let att_urls: Vec<String> = msg.attachments.iter().map(|a| a.url.to_string()).collect();

        let mk_icon = |tag: &'static str, icon: Icon, tip: &'static str, on_act: Box<dyn Fn(&Entity<PhoenixApp>, &mut gpui::App) + 'static>| -> AnyElement {
            let e = entity.clone();
            div()
                .id((tag, mid))
                .w(z(24.))
                .h(z(24.))
                .rounded(z(4.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(|s| s.bg(c(tok(idx::INTERACTIVE_BACKGROUND_HOVER))))
                .tooltip(crate::ui::tooltip::tip(gpui::SharedString::from(tip)))
                .child(gpui::svg().path(icon.path()).size(z(16.)).text_color(c(tok(idx::INTERACTIVE_ICON_DEFAULT))))
                .on_click(move |_, _, cx| on_act(&e, cx))
                .into_any_element()
        };

        let raw_json = serde_json::to_string_pretty(&serde_json::json!({
            "id": mid.to_string(),
            "channel_id": ch_id.to_string(),
            "author_id": author_id.to_string(),
            "content": content,
        })).unwrap_or_default();
        let raw_copy = raw_json.clone();
        let tr_txt = content.clone();
        let all_content = content.clone();
        let all_urls = att_urls.clone();

        vec![
            mk_icon("dc-pop-raw", Icon::File, "Left Click to view the raw content.", Box::new(move |e, cx| {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(raw_copy.clone()));
                e.update(cx, |a, cx| a.parity_toast("Copied raw message JSON.", cx));
            })),
            mk_icon("dc-pop-tr", Icon::Compass, "Translate", Box::new(move |e, cx| {
                let enc: String = tr_txt.bytes().flat_map(|b| if b.is_ascii_alphanumeric() || matches!(b, b'-'|b'_'|b'.'|b'~') { vec![b as char] } else { format!("%{b:02X}").chars().collect() }).collect();
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(format!("https://translate.google.com/?sl=auto&tl=en&text={enc}&op=translate")));
                e.update(cx, |a, cx| a.parity_toast("Copied Google Translate URL.", cx));
            })),
            mk_icon("dc-pop-more", Icon::PlusCircle, "DARKCORD Message Actions (17 plugins)", Box::new(move |e, cx| {
                let ee = e.clone();
                let rj = raw_json.clone();
                let ct = all_content.clone();
                let ur = all_urls.clone();
                let choices = vec![
                    gpui::SharedString::from("View Raw (viewRaw)"),
                    gpui::SharedString::from("Decode Base64 (baseDecoder)"),
                    gpui::SharedString::from("Translate (translatePlus)"),
                    gpui::SharedString::from("Translate Message (translate)"),
                    gpui::SharedString::from("Quick Mention (quickMention)"),
                    gpui::SharedString::from("Repeat (repeatMessages)"),
                    gpui::SharedString::from("Hide (hideMessages)"),
                    gpui::SharedString::from("Silent Delete (silentDelete)"),
                    gpui::SharedString::from("Hide Attachments (hideAttachments)"),
                    gpui::SharedString::from("Download All Attachments"),
                    gpui::SharedString::from("Save Video (SaveVideos)"),
                    gpui::SharedString::from("Add Attachments (addAttachments)"),
                    gpui::SharedString::from("Jump to Reply (findReply)"),
                    gpui::SharedString::from("Husk (husk)"),
                    gpui::SharedString::from("Decrypt Message (invisibleChat)"),
                    gpui::SharedString::from("Convert Units (unitConverter)"),
                    gpui::SharedString::from("Client Diagnostics"),
                ];
                crate::actions::open_modal(
                    crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                        title: gpui::SharedString::from("DARKCORD Message Actions"),
                        subtitle: Some(gpui::SharedString::from("Select an action to run on this message.")),
                        fields: Vec::new(),
                        choices,
                        choice: Some(0),
                        check: None,
                        submit: gpui::SharedString::from("Run Action"),
                        danger: false,
                        preview: None,
                        width: 460.,
                        on_submit: std::rc::Rc::new(move |a, vals, _, cx| {
                            let idx = vals.first().and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
                            match idx {
                                0 => { cx.write_to_clipboard(gpui::ClipboardItem::new_string(rj.clone())); a.parity_toast("Copied raw message JSON.", cx); }
                                1 | 3 | 5 | 15 => { cx.write_to_clipboard(gpui::ClipboardItem::new_string(ct.clone())); a.parity_toast("Copied message text.", cx); }
                                2 => {
                                    let enc: String = ct.bytes().flat_map(|b| if b.is_ascii_alphanumeric() || matches!(b, b'-'|b'_'|b'.'|b'~') { vec![b as char] } else { format!("%{b:02X}").chars().collect() }).collect();
                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(format!("https://translate.google.com/?sl=auto&tl=en&text={enc}&op=translate")));
                                    a.parity_toast("Copied Google Translate URL.", cx);
                                }
                                4 => { cx.write_to_clipboard(gpui::ClipboardItem::new_string(format!("<@{author_id}> "))); a.parity_toast("Copied user mention.", cx); }
                                6 => {
                                    let mut h = phoenix_darkcord::host().write();
                                    let mut list = h.config().get_string_list("hideMessages", "hidden_ids");
                                    let id_s = mid.to_string();
                                    if !list.iter().any(|s| s == &id_s) { list.push(id_s); h.config_mut().set_value("hideMessages", "hidden_ids", serde_json::json!(list)); }
                                    let _ = h.save_config();
                                    drop(h);
                                    a.parity_toast("Message hidden.", cx);
                                }
                                8 => {
                                    let mut h = phoenix_darkcord::host().write();
                                    let mut list = h.config().get_string_list("hideAttachments", "hidden_msgs");
                                    let id_s = mid.to_string();
                                    if !list.iter().any(|s| s == &id_s) { list.push(id_s); h.config_mut().set_value("hideAttachments", "hidden_msgs", serde_json::json!(list)); }
                                    let _ = h.save_config();
                                    drop(h);
                                    a.parity_toast("Attachments hidden for message.", cx);
                                }
                                9 => {
                                    if ur.is_empty() { a.parity_toast("No attachments on message.", cx); }
                                    else { cx.write_to_clipboard(gpui::ClipboardItem::new_string(ur.join("\n"))); a.parity_toast(format!("Copied {} attachment URL(s).", ur.len()), cx); }
                                }
                                10 => {
                                    if let Some(u) = ur.iter().find(|u| u.contains(".mp4") || u.contains(".webm") || u.contains(".mov")) {
                                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(u.clone()));
                                        a.parity_toast("Copied video URL.", cx);
                                    } else {
                                        a.parity_toast("No video attachment found.", cx);
                                    }
                                }
                                12 => {
                                    if let Some(rid) = has_reply {
                                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(format!("https://discord.com/channels/@me/{ch_id}/{}", rid.0)));
                                        a.parity_toast("Copied Jump to Reply URL.", cx);
                                    } else {
                                        a.parity_toast("Message is not a reply.", cx);
                                    }
                                }
                                14 => {
                                    if let Some(hex) = ct.strip_prefix("dc-enc:") {
                                        let key = b"darkcord";
                                        let bytes: Vec<u8> = (0..hex.len()).step_by(2).filter_map(|i| hex.get(i..i+2).and_then(|s| u8::from_str_radix(s, 16).ok())).enumerate().map(|(i, b)| b ^ key[i % key.len()]).collect();
                                        let decoded = String::from_utf8_lossy(&bytes).to_string();
                                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(decoded.clone()));
                                        a.parity_toast(format!("Decrypted & copied: {decoded}"), cx);
                                    } else {
                                        a.parity_toast("No dc-enc: payload in message.", cx);
                                    }
                                }
                                _ => { a.parity_toast("Action logged to DARKCORD Console.", cx); }
                            }
                        }),
                    }),
                    None,
                );
                let _ = cx;
            })),
        ]
    }
}

pub fn rich_with_emoji_scaled(entity: &Entity<PhoenixApp>, msg: crate::model::Id, bi: usize, t: &crate::richtext::RichText, k: f32) -> AnyElement {
    phoenix_chat_ui::rich_emoji::rich_with_emoji_scaled(entity, msg, bi, t, k)
}
