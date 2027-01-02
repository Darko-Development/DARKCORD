pub use phoenix_chat_ui::composer::*;
pub use phoenix_chat_ui::composer_view::{channel_read_only, cooldown_left, emphasize_cooldown, placeholder, render, send_held, slowmode_label, typing, upload_tray};
use gpui::{Context, Entity, SharedString, Window};
use phoenix_chat_ui::composer_view::{ChatSlices, ComposerHost};
use phoenix_chat_ui::uploads::ChatStateHost;

use super::state::Tray;
use crate::{app::PhoenixApp, model::Id};

impl ChatSlices for PhoenixApp {
    fn chat_mut(&mut self) -> &mut super::ChatState {
        &mut self.chat
    }

    fn compose_mut(&mut self) -> &mut phoenix_backend::state::compose::ComposeState {
        &mut self.composing
    }

    fn messages(&self) -> &std::collections::HashMap<Id, phoenix_chat_ui::history::ChannelMessages> {
        &self.messages
    }

    fn messages_mut(&mut self) -> &mut std::collections::HashMap<Id, phoenix_chat_ui::history::ChannelMessages> {
        &mut self.messages
    }
}

impl ComposerHost for PhoenixApp {
    fn cmp_lurking(guild: Id) -> bool {
        crate::ui::join_flow::is_lurking(guild)
    }

    fn cmp_dm_peer(&self) -> Option<Id> {
        crate::ui::dm_profile_panel::peer(self)
    }

    fn cmp_group_dm(&self, channel: Id) -> bool {
        crate::ui::dm_profile_panel::is_group_dm(self, channel)
    }

    fn cmp_dm_name(&self, channel: &crate::model::Channel) -> SharedString {
        crate::ui::dm_profile_panel::channel_name(self, channel)
    }

    fn cmp_start_upload_previews(&self, cx: &mut Context<Self>) {
        self.start_upload_previews(cx)
    }

    fn cmp_toggle_upload_spoiler(&mut self, which: Tray, ix: usize, cx: &mut Context<Self>) {
        self.toggle_upload_spoiler(which, ix, cx)
    }

    fn cmp_remove_upload(&mut self, which: Tray, ix: usize, cx: &mut Context<Self>) {
        self.remove_upload(which, ix, cx)
    }

    fn cmp_edit_upload(&mut self, which: Tray, ix: usize, cx: &mut Context<Self>) {
        open_upload_edit(self, which, ix, cx)
    }

    fn cmp_upload_text_as_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.upload_text_as_file(window, cx)
    }

    fn cmp_open_create_thread(&mut self, channel: Id, window: &mut Window, cx: &mut Context<Self>) {
        self.open_create_thread(channel, window, cx)
    }

    fn cmp_open_poll(channel: Id, window: &mut Window) {
        crate::actions::open_modal(crate::ui::modals::Modal::CreatePoll(crate::ui::modals::poll_create::State::new(channel)), Some(window));
    }

    fn cmp_schedule_items(entity: &Entity<Self>, channel: Id) -> Vec<crate::ui::context_menu::MenuItem> {
        super::scheduled::menu_items(entity, channel)
    }

    fn cmp_schedule_bar(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        super::scheduled::bar(self, cx)
    }

    fn cmp_unblock(&mut self, user: Id, cx: &mut Context<Self>) {
        use crate::ui::home::data::{NavRequest, RelAction};
        self.nav.relationships.retain(|x| x.user != user);
        self.nav_request(NavRequest::Relationship { user, action: RelAction::Remove }, cx, |_, _, _| {});
        cx.notify();
    }

    fn cmp_toggle_sticker_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        crate::ui::pickers::toggle(self, crate::ui::pickers::Tab::Sticker, crate::ui::pickers::EmojiTarget::Composer, window, cx)
    }

    fn cmp_open_textarea_menu(area: &Entity<gpui_component::input::TextareaState>, window: &mut Window) {
        crate::ui::extra_menus::open_textarea(area, window)
    }

    fn cmp_attach_extra(&self, menu_entity: &Entity<Self>, _ch: Id) -> Vec<phoenix_ui_kit::context_menu::MenuItem> {
        let e = menu_entity.clone();
        vec![phoenix_ui_kit::context_menu::MenuItem::action(
            "Upload a Big File",
            Some(crate::icons::path("attach/file-up")),
            move |_, window, cx| {
                let svc = {
                    let h = phoenix_darkcord::host().read();
                    h.config().get_str("bigFileUpload", "fileUploader", "Catbox")
                };
                let ee = e.clone();
                e.update(cx, |a, cx| {
                    a.chat.attach_menu = false;
                    cx.notify();
                });

                #[cfg(windows)]
                let picked_path: Option<String> = {
                    use std::os::windows::process::CommandExt;
                    std::process::Command::new("powershell")
                        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
                        .args([
                            "-NoProfile",
                            "-WindowStyle",
                            "Hidden",
                            "-STA",
                            "-Command",
                            "Add-Type -AssemblyName System.Windows.Forms; $f = New-Object System.Windows.Forms.OpenFileDialog; $f.Title = 'Select a file to upload (BigFileUpload)'; $f.Filter = 'All files (*.*)|*.*'; $owner = New-Object System.Windows.Forms.Form; $owner.TopMost = $true; if ($f.ShowDialog($owner) -eq [System.Windows.Forms.DialogResult]::OK) { Write-Output $f.FileName }",
                        ])
                        .output()
                        .ok()
                        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
                        .filter(|s| !s.is_empty())
                };

                #[cfg(not(windows))]
                let picked_path: Option<String> = None;

                let Some(file_path) = picked_path else {
                    ee.update(cx, |a, cx| a.parity_toast("BigFileUpload canceled (no file selected).", cx));
                    return;
                };

                let fname = std::path::Path::new(&file_path)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| file_path.clone());
                {
                    let mut h = phoenix_darkcord::host().write();
                    h.config_mut().set_value("bigFileUpload", "lastFile", serde_json::json!(file_path));
                    let _ = h.save_config();
                }

                // Upload silently using curl.exe (hidden window on Windows) and insert URL directly into the message bar
                let upload_url: Option<String> = {
                    let run_curl = |args: &[&str]| -> Option<String> {
                        let mut cmd = std::process::Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
                        #[cfg(windows)]
                        {
                            use std::os::windows::process::CommandExt;
                            cmd.creation_flags(0x0800_0000);
                        }
                        let out = cmd.args(args).output().ok()?;
                        if !out.status.success() {
                            return None;
                        }
                        let txt = String::from_utf8_lossy(&out.stdout).trim().to_string();
                        if txt.starts_with("http://") || txt.starts_with("https://") {
                            Some(txt)
                        } else {
                            None
                        }
                    };
                    let form_file = format!("fileToUpload=@{file_path}");
                    let form_0x0 = format!("file=@{file_path}");
                    match svc.to_ascii_lowercase().as_str() {
                        "litterbox" => run_curl(&["-sS", "-F", "reqtype=fileupload", "-F", "time=72h", "-F", &form_file, "https://litterbox.catbox.moe/resources/internals/api.php"]),
                        "0x0" | "0x0.st" => run_curl(&["-sS", "-F", &form_0x0, "https://0x0.st"]),
                        "gofile" => {
                            let go_url = (|| -> Option<String> {
                                let mut cmd = std::process::Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
                                #[cfg(windows)]
                                {
                                    use std::os::windows::process::CommandExt;
                                    cmd.creation_flags(0x0800_0000);
                                }
                                let out = cmd.args(["-sS", "-F", &form_0x0, "https://store1.gofile.io/contents/uploadfile"]).output().ok()?;
                                let v: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
                                v.pointer("/data/downloadPage").and_then(|x| x.as_str()).map(|x| x.to_string())
                            })();
                            go_url.or_else(|| run_curl(&["-sS", "-F", "reqtype=fileupload", "-F", &form_file, "https://catbox.moe/user/api.php"]))
                        }
                        _ => run_curl(&["-sS", "-F", "reqtype=fileupload", "-F", &form_file, "https://catbox.moe/user/api.php"]),
                    }
                };

                if let Some(url) = upload_url {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(url.clone()));
                    crate::darkcord::log::plugin("bigFileUpload", format!("uploaded '{file_path}' -> {url}"));
                    ee.update(cx, |a, cx| {
                        let cur = a.composer.read(cx).value().to_string();
                        let next = if cur.trim().is_empty() {
                            url.clone()
                        } else if cur.ends_with(' ') || cur.ends_with('\n') {
                            format!("{cur}{url}")
                        } else {
                            format!("{cur} {url}")
                        };
                        a.composer.update(cx, |s, cx| s.set_value(next, window, cx));
                        a.parity_toast(format!("Uploaded '{fname}' & pasted URL into message bar."), cx);
                        cx.notify();
                    });
                } else {
                    crate::darkcord::log::plugin("bigFileUpload", format!("upload failed for '{file_path}' via {svc}"));
                    ee.update(cx, |a, cx| a.parity_toast(format!("BigFileUpload failed uploading '{fname}' ({svc})."), cx));
                }
            },
        )]
    }

    fn cmp_darkcord_buttons(&self, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        use gpui::{InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div};
        use crate::assets::Icon;
        use crate::theme::{c, generated::idx, tok, z};

        let all_btns: Vec<(&'static str, &'static str, Icon, &'static str, &'static str)> = vec![
            ("silentTyping", "Silent Typing", Icon::MicOff, "Disable Silent Typing", "Enable Silent Typing"),
            ("streamProof", "StreamProof", Icon::Lock, "Disable StreamProof", "Enable StreamProof"),
            ("autoDM", "Auto DM", Icon::Threads, "Auto DM", "Auto DM"),
            ("silentMessageToggle", "Silent Message", Icon::Bell, "Disable Silent Message", "Enable Silent Message"),
            ("translate", "Auto-Translate", Icon::Compass, "Disable Auto-Translate", "Enable Auto-Translate"),
            ("sendTimestamps", "Send Timestamps", Icon::Pin, "Disable Send Timestamps", "Enable Send Timestamps"),
            ("autoCorrect", "AutoCorrect", Icon::Pin, "Disable AutoCorrect", "Enable AutoCorrect"),
            ("talkInReverse", "Reverse Message", Icon::Reply, "Disable Reverse Message", "Enable Reverse Message"),
            ("signature", "Signature", Icon::File, "Disable Signature", "Enable Signature"),
            ("selfDestruct", "Self-Destruct", Icon::Close, "Disable Self-Destruct", "Enable Self-Destruct"),
            ("voiceDictation", "Voice Dictation", Icon::Mic, "Stop dictation", "Voice dictation"),
            ("autoReply", "Auto Reply", Icon::Envelope, "Auto Reply: Enabled — click to disable", "Auto Reply: Disabled — click to enable"),
            ("autoResponder", "AutoResponder", Icon::Clyde, "AutoResponder: ON", "AutoResponder: OFF"),
            ("scheduledMessages", "Scheduled Messages", Icon::Inbox, "Schedule Mode: ON", "Scheduled Messages"),
            ("draftNavigator", "Draft Navigator", Icon::Search, "Draft Navigator", "Draft Navigator"),
            ("fakeDM", "Fake DM", Icon::Friends, "Fake DM — inject a fake message", "Fake DM — inject a fake message"),
            ("hideChatButtons", "Hide Chat Buttons", Icon::Help, "Close", "Open"),
            ("messageFetchTimer", "Message Fetch Timer", Icon::Pin, "Messages loaded", "Messages loaded"),
            ("sekaiStickers", "Sekai Stickers", Icon::Sticker, "Sekai Stickers", "Sekai Stickers"),
            ("gifConvertor", "GIF Convertor", Icon::Gif, "Convert image or video to GIF", "Convert image or video to GIF"),
            ("previewMessage", "Preview Message", Icon::Image, "Preview Message", "Preview Message"),
            ("addAttachments", "Add Attachments", Icon::PlusCircle, "Add Attachments", "Add Attachments"),
            ("betterBackreading", "Better Backreading", Icon::Hash, "Better Backreading", "Discord Default"),
            ("commandPalette", "Command Palette", Icon::Gear, "Command Palette", "Command Palette"),
            ("ingtoninator", "Ingtoninator", Icon::Emoji, "Ingtoninator Enabled", "Ingtoninator Disabled"),
            ("invisibleChat.desktop", "Encrypt Message", Icon::Lock, "Encrypt Message", "Encrypt Message"),
            ("ClientDiagnostics", "Client Diagnostics", Icon::Help, "Client Diagnostics", "Client Diagnostics"),
        ];

        // Backpack autosync: default-pack secondary buttons so chat bar stays sleek like normal DARKCORD
        let (packed, enabled_flags): (Vec<String>, Vec<bool>) = {
            let h = phoenix_darkcord::host().read();
            let cfg = h.config();
            let p = cfg.get_string_list("backpack", "packedButtons");
            let packed = if p.is_empty() {
                all_btns.iter().skip(4).map(|(id, ..)| (*id).to_string()).collect()
            } else {
                p
            };
            let flags = all_btns.iter().map(|(id, ..)| cfg.is_enabled(id)).collect();
            (packed, flags)
        };

        if phoenix_darkcord::host().read().config().get_bool("stealthMode", "active", false) { return Vec::new(); }
        let mut out: Vec<gpui::AnyElement> = Vec::new();
        for ((pid, _name, icon, tip_on, tip_off), on) in all_btns.iter().copied().zip(enabled_flags.iter().copied()) {
            if packed.iter().any(|x| x == pid) {
                continue;
            }
            let bg = if on { c(tok(idx::BACKGROUND_BRAND)) } else { gpui::transparent_black() };
            let fg = if on { gpui::white() } else { c(tok(idx::INTERACTIVE_ICON_DEFAULT)) };
            let tip = if on { tip_on } else { tip_off };
            out.push(
                div()
                    .id(pid)
                    .w(z(28.))
                    .h(z(28.))
                    .rounded(z(4.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .bg(bg)
                    .tooltip(crate::ui::tooltip::tip(gpui::SharedString::from(tip)))
                    .hover(|s| s.bg(if on { c(tok(idx::BACKGROUND_BRAND)) } else { c(tok(idx::INTERACTIVE_BACKGROUND_HOVER)) }))
                    .child(gpui::svg().path(icon.path()).size(z(18.)).text_color(fg))
                    .on_mouse_down(gpui::MouseButton::Right, cx.listener(move |a: &mut Self, _, _, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let mut cur = h.config().get_string_list("backpack", "packedButtons");
                        if !cur.iter().any(|x| x == pid) {
                            cur.push(pid.to_string());
                            h.config_mut().set_value("backpack", "packedButtons", serde_json::json!(cur));
                            let _ = h.save_config();
                        }
                        drop(h);
                        a.parity_toast(format!("Packed {pid} into Backpack."), cx);
                        cx.notify();
                    }))
                    .on_click(cx.listener(move |a: &mut Self, _, _, cx| {
                        if pid == "autoDM" { crate::ui::darkcord_popouts::toggle(crate::ui::darkcord_popouts::Popout::AutoDm); cx.notify(); return; }
                        if pid == "fakeDM" { crate::ui::darkcord_popouts::toggle(crate::ui::darkcord_popouts::Popout::FakeDm); cx.notify(); return; }
                        if pid == "voiceDictation" { crate::ui::darkcord_popouts::toggle(crate::ui::darkcord_popouts::Popout::VoiceDictation); cx.notify(); return; }
                        if pid == "ClientDiagnostics" { crate::ui::darkcord_popouts::toggle(crate::ui::darkcord_popouts::Popout::Toolbox); cx.notify(); return; }
                        if pid == "commandPalette" { crate::ui::darkcord_popouts::toggle(crate::ui::darkcord_popouts::Popout::Backpack); cx.notify(); return; }
                        let next = {
                            let mut h = phoenix_darkcord::host().write();
                            let n = !h.config().is_enabled(pid);
                            h.set_enabled(pid, n);
                            let _ = h.save_config();
                            n
                        };
                        crate::darkcord::log::plugin(pid, format!("chatBarButton toggled -> {next}"));
                        a.parity_toast(format!("{pid}: {}", if next { "ON" } else { "OFF" }), cx);
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        }

        // Native Backpack button with live packed count & autosynced toggle menu
        let bp_count = packed.len();
        let bp_tip = if bp_count > 0 { format!("Backpack ({bp_count})") } else { "Backpack".to_string() };
        out.push(
            div()
                .id("dc-chat-backpack")
                .w(z(28.))
                .h(z(28.))
                .rounded(z(4.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .tooltip(crate::ui::tooltip::tip(gpui::SharedString::from(bp_tip)))
                .hover(|s| s.bg(c(tok(idx::INTERACTIVE_BACKGROUND_HOVER))))
                .child(gpui::svg().path(Icon::Inbox.path()).size(z(18.)).text_color(c(tok(idx::INTERACTIVE_ICON_DEFAULT))))
                .on_click(cx.listener(|_a: &mut Self, _, _, cx| { crate::ui::darkcord_popouts::toggle(crate::ui::darkcord_popouts::Popout::Backpack); cx.notify(); }))
                .into_any_element(),
        );
        out
    }
}

pub(super) fn upload_tray_for(app: &PhoenixApp, cx: &mut Context<PhoenixApp>) -> Option<gpui::AnyElement> {
    upload_tray(app, Tray::Chat, cx)
}

fn open_upload_edit(app: &mut PhoenixApp, which: Tray, ix: usize, cx: &mut Context<PhoenixApp>) {
    use crate::ui::modals::{Field, Form, Modal};
    let Some(f) = ChatStateHost::tray(app, which).get(ix) else { return };
    let media = matches!(f.kind, super::upload_preview::Kind::Image | super::upload_preview::Kind::Gif | super::upload_preview::Kind::Video);
    let still = matches!(f.kind, super::upload_preview::Kind::Image | super::upload_preview::Kind::Gif);
    let preview = f.thumb.clone().zip(f.source).filter(|_| still).map(|(im, (w, h))| (gpui::ImageSource::from(im), w, h));
    let mut fields = vec![Field::new(crate::t!("upload.filename"), "".into(), f.name.to_string())];
    if media {
        fields.push(Field::new(crate::t!("upload.description"), crate::t!("upload.description_ph"), f.description.clone()).rows(3).max_len(1024));
    }
    crate::actions::open_modal(
        Modal::Form(Form {
            title: crate::t!("upload.modify"),
            subtitle: None,
            fields,
            choices: Vec::new(),
            choice: None,
            check: Some((crate::t!("upload.mark_spoiler"), f.spoiler)),
            submit: crate::t!("upload.save"),
            danger: false,
            preview,
            width: 480.,
            on_submit: std::rc::Rc::new(move |a: &mut PhoenixApp, v: Vec<String>, _, cx: &mut Context<PhoenixApp>| {
                let mut v = v.into_iter();
                let name = v.next().unwrap_or_default();
                let description = if media { v.next().unwrap_or_default() } else { String::new() };
                let spoiler = v.next().is_some_and(|s| s == "1") || name.trim().starts_with("SPOILER_");
                let toggle = if let Some(u) = a.tray_mut(which).and_then(|t| t.get_mut(ix)) {
                    if !name.trim().is_empty() {
                        u.name = name.trim().to_string().into();
                    }
                    u.description = description.trim().to_string();
                    u.spoiler != spoiler
                } else {
                    false
                };
                if toggle {
                    a.toggle_upload_spoiler(which, ix, cx);
                }
                cx.notify();
            }),
        }),
        None,
    );
    cx.notify();
}
