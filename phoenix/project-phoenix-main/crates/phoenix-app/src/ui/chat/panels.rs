use std::rc::Rc;

use gpui::{
    AnyElement, Context, Div, Entity, FontWeight, IntoElement, ParentElement, SharedString, Styled, Window,
    div,
};
pub use phoenix_chat_ui::menu_targets::{arm_menu_media, set_menu_item, set_menu_link, set_menu_media};
pub use phoenix_chat_ui::panels::*;
pub use phoenix_chat_ui::panels_view::{drop_overlay, jump_bar, new_messages_bar, overlays, thread_panel};
use phoenix_chat_ui::panels_view::{ChatPanelsHost, Zone};
use phoenix_chat_ui::thread_panel::ThreadHost;

use phoenix_chat_ui::favorites::apply_favorite;

use crate::{
    app::PhoenixApp,
    model::Message,
    theme::z,
    ui::context_menu,
};

pub use phoenix_chat_ui::favorites::unicode_fav_key;

impl phoenix_chat_ui::favorites::FavoritesHost for PhoenixApp {
    fn favorites(cx: &gpui::App) -> Option<&phoenix_backend::types::pickers::Frecency> {
        cx.try_global::<crate::ui::pickers::Pickers>().and_then(|p| p.frecency.as_ref())
    }

    fn favorites_mut(cx: &mut gpui::App) -> Option<&mut phoenix_backend::types::pickers::Frecency> {
        if !cx.has_global::<crate::ui::pickers::Pickers>() {
            return None;
        }
        cx.global_mut::<crate::ui::pickers::Pickers>().frecency.as_mut()
    }

    fn set_favorite_expression(&mut self, req: crate::actions::ActionRequest, cx: &mut Context<Self>) {
        PhoenixApp::set_favorite_expression(self, req, cx)
    }
}

impl phoenix_chat_ui::favorites::ReactionPickerHost for PhoenixApp {
    fn reaction_choices(&self, cx: &mut Context<Self>) -> Vec<phoenix_chat_ui::favorites::ReactionChoice> {
        use crate::ui::pickers::grid::PickItem;
        crate::ui::pickers::grid::build(self, "", true, cx)
            .items
            .into_iter()
            .take(12)
            .map(|it| {
                let (token, emoji_id): (SharedString, _) = match &it {
                    PickItem::Unicode(ix) => (crate::ui::pickers::emoji::glyph(*ix).into(), None),
                    PickItem::Custom(em) => (em.token().into(), Some(em.id)),
                };
                phoenix_chat_ui::favorites::ReactionChoice { token, emoji_id, name: it.name() }
            })
            .collect()
    }
}

fn sync_gif_favorites(cx: &mut gpui::App) {
    if !cx.has_global::<crate::ui::pickers::Pickers>() || !cx.has_global::<crate::ui::pickers::GifState>() {
        return;
    }
    let Some(favs) = cx.global::<crate::ui::pickers::Pickers>().frecency.as_ref().map(|f| f.favorite_gifs.clone()) else { return };
    let label = crate::t!("picker.favorites");
    let g = cx.global_mut::<crate::ui::pickers::GifState>();
    if g.shown.as_deref() == Some(label.as_ref()) {
        g.results = favs;
    }
}

impl PhoenixApp {
    pub(crate) fn set_favorite_expression(&mut self, req: crate::actions::ActionRequest, cx: &mut Context<Self>) {
        apply_favorite::<Self>(&req, false, cx);
        sync_gif_favorites(cx);
        let back = req.clone();
        self.action(req, cx, move |a, r, cx| {
            match r {
                Ok(_) => {
                    if cx.try_global::<crate::ui::pickers::Pickers>().is_some_and(|p| p.frecency.is_none()) {
                        crate::ui::pickers::load_frecency(a, cx);
                    }
                }
                Err(e) => {
                    apply_favorite::<Self>(&back, true, cx);
                    sync_gif_favorites(cx);
                    crate::ui::pickers::soundboard::refresh(a, cx);
                    a.parity_toast(e.0, cx);
                }
            }
            cx.notify();
        });
        cx.notify();
    }
}

impl phoenix_chat_ui::message_menu::MenuHost for PhoenixApp {
    fn menu_message(&self, channel: crate::model::Id, msg: crate::model::Id) -> Option<&Message> {
        self.messages.get(&channel).and_then(|x| x.msgs.iter().find(|x| x.id == msg))
    }

    fn menu_quick_reactions(&self, guild: Option<crate::model::Id>) -> Vec<phoenix_chat_ui::state::QuickReaction> {
        self.chat.quick_reactions_for(guild, self.backend.has_premium(), 4)
    }

    fn menu_app_items(&self, ch: crate::model::Id, id: crate::model::Id, cx: &mut Context<Self>) -> Vec<context_menu::MenuItem> {
        if self.sel.channel != Some(ch) {
            return Vec::new();
        }
        super::slash::ensure_loaded(self, cx);
        let e = cx.entity();
        super::slash::message_commands(self, cx)
            .into_iter()
            .map(|c| {
                let ee = e.clone();
                let icon = super::slash::app_icon(&c, 20.);
                let label: SharedString = c.name.clone().into();
                let run: context_menu::Handler = Rc::new(move |_, _, cx| {
                    let c = c.clone();
                    ee.update(cx, |a, cx| {
                        a.chat.menu = None;
                        super::slash::run_message_command(a, c, ch, id, cx)
                    })
                });
                context_menu::MenuItem::leading(label, icon, None, Some(run))
            })
            .collect()
    }

    fn menu_interaction_item(&self, id: crate::model::Id, e: &Entity<Self>) -> Option<context_menu::MenuItem> {
        use context_menu::MenuItem;
        let info = crate::commands::store::interaction_info(id)?;
        let installed = crate::t!("msg.interaction_installed", app = info.app_name.clone());
        let profile = |u: crate::model::Id| -> context_menu::Handler {
            let ee = e.clone();
            Rc::new(move |_, _, cx| ee.update(cx, |a, cx| a.open_profile_modal(u, cx)))
        };
        let mut sub = Vec::new();
        if let Some(g) = info.guild_owner.and_then(|g| self.guilds.iter().find(|x| x.id == g)) {
            let icon = crate::ui::invite::guild_icon(Some(&g.icon), &g.name, 18.);
            sub.push(MenuItem::leading(g.name.clone(), icon, Some(installed), None));
        } else if let Some(u) = info.user_owner.and_then(|u| self.users.get(&u)) {
            sub.push(MenuItem::leading(u.name.clone(), crate::ui::avatar(Some(u), 18.), Some(installed), Some(profile(u.id))));
        }
        if let Some(u) = info.user.as_ref() {
            let known = self.users.get(&u.id).unwrap_or(u);
            sub.push(MenuItem::leading(known.name.clone(), crate::ui::avatar(Some(known), 18.), Some(crate::t!("msg.interaction_triggered")), Some(profile(u.id))));
        }
        Some(MenuItem::submenu_with_icon(crate::t!("msg.view_interaction_info"), "info", sub))
    }

    fn menu_tail_items(&self, id: crate::model::Id, voice_file: Option<SharedString>, cx: &mut Context<Self>) -> Vec<context_menu::MenuItem> {
        let e = cx.entity();
        let target = phoenix_chat_ui::menu_targets::armed_item();
        let favorite = target.as_ref().and_then(|t| phoenix_chat_ui::favorites::favorite_item(&e, t, cx));
        let voice = voice_file.map(|url| {
            let ee = e.clone();
            context_menu::MenuItem::action(crate::t!("msg.save_voice_file"), Some(crate::icons::path("download")), move |_, _, cx| {
                let u = url.clone();
                ee.update(cx, |a, cx| {
                    a.chat.menu = None;
                    phoenix_menus_ui::host::MenusHost::save_image(a, u, cx)
                })
            })
        });
        let mut items = phoenix_chat_ui::menu_targets::tail_items(phoenix_chat_ui::menu_targets::TailItems {
            developer_mode: self.prefs.synced.developer_mode,
            msg: id,
            target,
            favorite,
            voice,
            media: |url| crate::ui::extra_menus::image_items(&e, url),
            link: |url| crate::ui::extra_menus::native_link_items(&e, url),
        });

        let msg_snapshot = self.messages.iter().find_map(|(ch, entry)| {
            entry.msgs.iter().find(|m| m.id == id).map(|m| (*ch, m.author, m.content.to_string()))
        });
        let msg_channel_id = msg_snapshot.as_ref().map(|(ch, _, _)| *ch);
        let msg_guild_id = msg_snapshot.as_ref().and_then(|(ch, _, _)| self.channels.get(ch).and_then(|c| c.guild));
        let msg_author_name = msg_snapshot
            .as_ref()
            .and_then(|(_, author, _)| self.users.get(author).map(|u| u.display_name.to_string()))
            .unwrap_or_else(|| "Unknown".to_string());
        let mut dc_items: Vec<context_menu::MenuItem> = Vec::new();
        let mut check_link_item: Option<context_menu::MenuItem> = None;
        let msg_content = msg_snapshot.as_ref().map(|(_, _, c)| c.clone()).unwrap_or_default();
        if let Some((ch, author, content)) = msg_snapshot {
            let ee_check = e.clone();
            let content_check = content.clone();
            check_link_item = Some(context_menu::MenuItem::action("Check Link Safety", Some(crate::icons::path("shield")), move |_, _, cx| {
                let all_links = crate::darkcord::scan_all_message_links(&content_check);
                if all_links.is_empty() {
                    crate::darkcord::log::info("LinkChecker", format!("Message {} checked: no URLs found", id.0));
                    ee_check.update(cx, |a, cx| a.parity_toast("Link Checker: No URLs found in this message.", cx));
                    return;
                }
                let mut dangerous = 0usize;
                let mut suspicious = 0usize;
                let mut safe = 0usize;
                let mut lines: Vec<String> = Vec::new();
                for r in &all_links {
                    let sev_label = match r.severity {
                        crate::darkcord::LinkSeverity::Dangerous => { dangerous += 1; "DANGEROUS" }
                        crate::darkcord::LinkSeverity::Suspicious => { suspicious += 1; "SUSPICIOUS" }
                        crate::darkcord::LinkSeverity::Safe => { safe += 1; "SAFE" }
                    };
                    let host_display = if r.hostname.is_empty() { "(unknown host)" } else { r.hostname.as_str() };
                    let reason_display = if r.reasons.is_empty() {
                        "No known IP logger, phishing, shortener, or dangerous extension patterns detected.".to_string()
                    } else {
                        r.reasons.join(" | ")
                    };
                    lines.push(format!("[{sev_label}] {host_display}\n  URL: {}\n  Details: {reason_display}", r.url));
                    if r.is_bad {
                        crate::darkcord::log::alert("LinkChecker", format!("[{sev_label}] {} ({host_display}): {reason_display}", r.url));
                    } else {
                        crate::darkcord::log::info("LinkChecker", format!("[SAFE] {} ({host_display})", r.url));
                    }
                }
                let summary = format!(
                    "Scanned {} link(s): {} dangerous, {} suspicious, {} safe.\n\n{}",
                    all_links.len(),
                    dangerous,
                    suspicious,
                    safe,
                    lines.join("\n\n"),
                );
                let title = if dangerous > 0 {
                    format!("Link Safety Report — {dangerous} DANGEROUS")
                } else if suspicious > 0 {
                    format!("Link Safety Report — {suspicious} Suspicious")
                } else {
                    format!("Link Safety Report — All {safe} Safe")
                };
                let report_copy = summary.clone();
                let ee_copy = ee_check.clone();
                crate::actions::open_modal(
                    crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                        title: SharedString::from(title),
                        subtitle: Some(SharedString::from(summary)),
                        fields: Vec::new(),
                        choices: Vec::new(),
                        choice: None,
                        check: None,
                        submit: SharedString::from("Copy Report"),
                        danger: dangerous > 0,
                        preview: None,
                        width: 540.,
                        on_submit: Rc::new(move |a, _, _, cx| {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(report_copy.clone()));
                            a.parity_toast("Link safety report copied to clipboard.", cx);
                        }),
                    }),
                    None,
                );
            }));

            let ee_zw = e.clone();
            let content_zw = content.clone();
            let zw_item = Some(context_menu::MenuItem::action("Zero-Width Sanitize Check", Some(crate::icons::path("shield")), move |_, _, cx| {
                let cleaned = phoenix_darkcord::plugins::darko::ZeroWidthSanitizerPlugin::strip(&content_zw);
                let removed = content_zw.chars().count().saturating_sub(cleaned.chars().count());
                if removed == 0 {
                    ee_zw.update(cx, |a, cx| a.parity_toast("ZeroWidthSanitizer: No hidden chars found.", cx));
                    return;
                }
                let mut counts: std::collections::BTreeMap<u32, usize> = std::collections::BTreeMap::new();
                for ch_c in content_zw.chars() {
                    if matches!(ch_c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FEFF}' | '\u{00AD}') {
                        *counts.entry(ch_c as u32).or_insert(0) += 1;
                    }
                }
                let breakdown = if counts.is_empty() {
                    format!("{removed} invisible character(s) removed.")
                } else {
                    counts
                        .into_iter()
                        .map(|(cp, n)| format!("U+{cp:04X} ×{n}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                phoenix_darkcord::log::warn("ZeroWidthSanitizer", format!("msg={} has {} invisible char(s): {}", id.0, removed, breakdown));
                let summary = format!(
                    "Removed {removed} invisible character(s).

Detected: {breakdown}

Cleaned text:
{cleaned}"
                );
                let copy_val = cleaned.clone();
                let ee_copy = ee_zw.clone();
                crate::actions::open_modal(
                    crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                        title: SharedString::from(format!("Zero-Width Sanitizer — {removed} Hidden Char(s)")),
                        subtitle: Some(SharedString::from(summary)),
                        fields: Vec::new(),
                        choices: Vec::new(),
                        choice: None,
                        check: None,
                        submit: SharedString::from("Copy Cleaned Text"),
                        danger: true,
                        preview: None,
                        width: 520.,
                        on_submit: Rc::new(move |a, _, _, cx| {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(copy_val.clone()));
                            a.parity_toast("Cleaned text copied to clipboard.", cx);
                        }),
                    }),
                    None,
                );
            }));
            if let Some(item) = zw_item { dc_items.push(item); }

            let content_copy = content.clone();
            dc_items.push(context_menu::MenuItem::action("Copy Message Text", Some(crate::icons::path("chat/copy")), move |_, _, cx| {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(content_copy.clone()));
            }));

            let ee_b64 = e.clone();
            let content_b64 = content.clone();
            dc_items.push(context_menu::MenuItem::action("Base64 Decode Check", Some(crate::icons::path("file")), move |_, _, cx| {
                let mut found: Vec<(String, String)> = Vec::new();
                for token in content_b64.split_whitespace() {
                    let trimmed = token.trim_matches(|c: char| matches!(c, '`' | '"' | '\'' | '(' | ')' | '[' | ']' | ',' | ';'));
                    if trimmed.len() >= 8 {
                        if let Some(dec) = phoenix_darkcord::plugins::wave2_logic::BaseDecoderPlugin::decode_base64(trimmed) {
                            found.push((trimmed.to_string(), dec));
                        }
                    }
                }
                if found.is_empty() {
                    ee_b64.update(cx, |a, cx| a.parity_toast("BaseDecoder: No valid Base64 token found.", cx));
                    return;
                }
                let details = found
                    .iter()
                    .map(|(tok, dec)| format!("Token: {tok}
Decoded: {dec}"))
                    .collect::<Vec<_>>()
                    .join("

");
                let copy_val = found
                    .iter()
                    .map(|(_, dec)| dec.as_str())
                    .collect::<Vec<_>>()
                    .join("
");
                crate::darkcord::log::plugin("baseDecoder", format!("msg={} decoded {} token(s)", id.0, found.len()));
                let ee_copy = ee_b64.clone();
                crate::actions::open_modal(
                    crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                        title: SharedString::from(format!("Base64 Decoded — {} Token(s)", found.len())),
                        subtitle: Some(SharedString::from(details)),
                        fields: Vec::new(),
                        choices: Vec::new(),
                        choice: None,
                        check: None,
                        submit: SharedString::from("Copy Decoded"),
                        danger: false,
                        preview: None,
                        width: 520.,
                        on_submit: Rc::new(move |a, _, _, cx| {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(copy_val.clone()));
                            a.parity_toast("Decoded text copied to clipboard.", cx);
                        }),
                    }),
                    None,
                );
            }));

            let ee_norm = e.clone();
            let content_norm = content.clone();
            dc_items.push(context_menu::MenuItem::action("Normalize Discord Links", Some(crate::icons::path("info")), move |_, _, cx| {
                let normalized = phoenix_darkcord::plugins::wave2_logic::NormalizeMessageLinksPlugin::normalize(&content_norm);
                if normalized != content_norm {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(normalized.clone()));
                    crate::darkcord::log::plugin("normalizeMessageLinks", format!("msg={} copied normalized link(s)", id.0));
                    ee_norm.update(cx, |a, cx| a.parity_toast("Normalized Discord link(s) copied!", cx));
                } else {
                    ee_norm.update(cx, |a, cx| a.parity_toast("No canary/ptb Discord links to normalize.", cx));
                }
            }));

            let ee_sl = e.clone();
            let content_sl = content.clone();
            dc_items.push(context_menu::MenuItem::action("Convert Music Link (SongLink)", Some(crate::icons::path("info")), move |_, _, cx| {
                let converted = content_sl.split_whitespace().find_map(|tok| {
                    phoenix_darkcord::plugins::extra::SongLinkPlugin::convert_url(tok)
                });
                let msg_text = match converted {
                    Some(url) => {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(url.clone()));
                        crate::darkcord::log::plugin("songLink.desktop", format!("msg={} -> {url}", id.0));
                        "SongLink URL copied to clipboard!".to_string()
                    }
                    None => "SongLink: No supported music URL found.".to_string(),
                };
                ee_sl.update(cx, |a, cx| a.parity_toast(msg_text, cx));
            }));

            let ee_play = e.clone();
            let content_play = content.clone();
            dc_items.push(context_menu::MenuItem::action("Play in Music Tool", Some(crate::icons::path("play")), move |_, _, cx| {
                let maybe_url = content_play.split_whitespace().find(|tok| {
                    let tl = tok.to_ascii_lowercase();
                    tl.starts_with("http://") || tl.starts_with("https://")
                });
                match maybe_url {
                    Some(u) => {
                        let url = u.to_string();
                        crate::darkcord::soundcord_set_track(url.clone(), "DARKCORD".to_string(), url.clone());
                        crate::darkcord::play_music_url(&url, "soundcloudPlayer");
                        crate::darkcord::log::plugin("soundcloudPlayer", format!("playing msg={} url={url}", id.0));
                        ee_play.update(cx, |a, cx| a.parity_toast("Playing URL in Darko Music Tool...", cx));
                    }
                    None => {
                        ee_play.update(cx, |a, cx| a.parity_toast("No audio/media URL found in message.", cx));
                    }
                }
            }));


            let ee_raw = e.clone();
            let content_raw = content.clone();
            dc_items.push(context_menu::MenuItem::action("View Raw", Some(crate::icons::path("file")), move |_, _, cx| {
                let payload = serde_json::json!({
                    "id": id.0.to_string(),
                    "channel_id": msg_channel_id.map(|c| c.0.to_string()),
                    "author_id": author.0.to_string(),
                    "char_count": content_raw.chars().count(),
                    "byte_len": content_raw.len(),
                    "content": content_raw,
                });
                let pretty = serde_json::to_string_pretty(&payload).unwrap_or_else(|_| content_raw.clone());
                crate::darkcord::log::plugin(
                    "ViewRaw",
                    format!("msg={} ch={} author={} len={}", id.0, ch.0, author.0, content_raw.len()),
                );
                let copy_val = pretty.clone();
                let ee_copy = ee_raw.clone();
                crate::actions::open_modal(
                    crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                        title: SharedString::from(format!("View Raw Message — {}", id.0)),
                        subtitle: Some(SharedString::from(pretty)),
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
                            a.parity_toast("Raw message JSON copied to clipboard.", cx);
                        }),
                    }),
                    None,
                );
            }));
        }

        if let Some(ch_link) = msg_channel_id {
            let link_url = match msg_guild_id {
                Some(g) => format!("https://discord.com/channels/{}/{}/{}", g.0, ch_link.0, id.0),
                None => format!("https://discord.com/channels/@me/{}/{}", ch_link.0, id.0),
            };
            let ee_link = e.clone();
            dc_items.push(context_menu::MenuItem::action("Copy Message Link", Some(crate::icons::path("chat/link")), move |_, _, cx| {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(link_url.clone()));
                ee_link.update(cx, |a, cx| a.parity_toast("Message link copied to clipboard.", cx));
            }));
        }
        if !msg_content.is_empty() {
            let ee_rgs = e.clone();
            let content_rgs = msg_content.clone();
            dc_items.push(context_menu::MenuItem::action("Replace Google Search", Some(crate::icons::path("search")), move |_, _, cx| {
                let engine = crate::darkcord::host().read().config().get_str("replaceGoogleSearch", "customEngineURL", "https://duckduckgo.com/?q=");
                let mut replaced = content_rgs.clone();
                let mut changed = false;
                for pat in ["https://www.google.com/search?q=", "https://google.com/search?q=", "http://www.google.com/search?q="] {
                    if replaced.contains(pat) {
                        replaced = replaced.replace(pat, &engine);
                        changed = true;
                    }
                }
                if changed {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(replaced.clone()));
                    crate::darkcord::log::plugin("replaceGoogleSearch", format!("msg={} rewritten link copied", id.0));
                    ee_rgs.update(cx, |a, cx| a.parity_toast("Rewritten search link copied to clipboard!", cx));
                } else {
                    ee_rgs.update(cx, |a, cx| a.parity_toast("No Google search URL found in message.", cx));
                }
            }));
        }
        if let Some(ch_exp) = msg_channel_id {
            // exportMessages (exact label from src/plugins/exportMessages/index.tsx:113)
            let ee_exp = e.clone();
            let content_exp = msg_content.clone();
            let author_exp = msg_author_name.clone();
            dc_items.push(context_menu::MenuItem::action("Export Message", Some(crate::icons::path("download")), move |_, _, cx| {
                let dir = crate::darkcord::darkcord_data_dir().join("exported-messages");
                let _ = std::fs::create_dir_all(&dir);
                let out = dir.join(format!("{}.json", id.0));
                let payload = serde_json::json!({
                    "id": id.0.to_string(),
                    "channel_id": ch_exp.0.to_string(),
                    "guild_id": msg_guild_id.map(|g| g.0.to_string()),
                    "author": author_exp,
                    "content": content_exp,
                });
                let pretty = serde_json::to_string_pretty(&payload).unwrap_or_default();
                let _ = std::fs::write(&out, &pretty);
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(pretty));
                crate::darkcord::log::plugin("exportMessages", format!("exported msg={} -> {:?}", id.0, out));
                ee_exp.update(cx, |a, cx| a.parity_toast("Exported message JSON to exported-messages/ & copied.", cx));
            }));

            // quoter (exact label from src/plugins/quoter/index.tsx:79)
            if !msg_content.is_empty() {
                let ee_q = e.clone();
                let content_q = msg_content.clone();
                let author_q = msg_author_name.clone();
                dc_items.push(context_menu::MenuItem::action("Quote", Some(crate::icons::path("settings/quote")), move |_, _, cx| {
                    let quote_text = format!("\"{content_q}\"\n— {author_q}");
                    let copy_val = quote_text.clone();
                    let ee_copy = ee_q.clone();
                    crate::actions::open_modal(
                        crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                            title: SharedString::from(format!("Quote — {author_q}")),
                            subtitle: Some(SharedString::from(quote_text)),
                            fields: Vec::new(),
                            choices: Vec::new(),
                            choice: None,
                            check: None,
                            submit: SharedString::from("Copy Quote"),
                            danger: false,
                            preview: None,
                            width: 480.,
                            on_submit: Rc::new(move |a, _, _, cx| {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(copy_val.clone()));
                                a.parity_toast("Quote copied to clipboard.", cx);
                            }),
                        }),
                        None,
                    );
                }));
            }
        }
        if !msg_content.is_empty() {
            // unitConverter (exact label from src/plugins/unitConverter/index.tsx:59)
            let ee_uc = e.clone();
            let content_uc = msg_content.clone();
            dc_items.push(context_menu::MenuItem::action("Convert Units", Some(crate::icons::path("sort")), move |_, _, cx| {
                let mut results: Vec<String> = Vec::new();
                let tokens: Vec<&str> = content_uc.split_whitespace().collect();
                for i in 0..tokens.len() {
                    let raw = tokens[i].trim_matches(|c: char| matches!(c, ',' | '.' | ';' | '(' | ')' | '!' | '?'));
                    let (num_str, unit_inline) = {
                        let split_at = raw.find(|c: char| !c.is_ascii_digit() && c != '.' && c != '-').unwrap_or(raw.len());
                        (&raw[..split_at], &raw[split_at..])
                    };
                    let Ok(val) = num_str.parse::<f64>() else { continue; };
                    let unit = if !unit_inline.is_empty() {
                        unit_inline.to_ascii_lowercase()
                    } else if i + 1 < tokens.len() {
                        tokens[i + 1].trim_matches(|c: char| matches!(c, ',' | '.' | ';' | '(' | ')' | '!' | '?')).to_ascii_lowercase()
                    } else {
                        continue;
                    };
                    let conv = match unit.as_str() {
                        "c" | "°c" | "celsius" => Some(format!("{val}°C = {:.1}°F", val * 9.0 / 5.0 + 32.0)),
                        "f" | "°f" | "fahrenheit" => Some(format!("{val}°F = {:.1}°C", (val - 32.0) * 5.0 / 9.0)),
                        "km" | "kilometers" | "kilometres" => Some(format!("{val} km = {:.2} mi", val * 0.621371)),
                        "mi" | "mile" | "miles" => Some(format!("{val} mi = {:.2} km", val * 1.60934)),
                        "m" | "meter" | "meters" | "metre" | "metres" => Some(format!("{val} m = {:.2} ft", val * 3.28084)),
                        "ft" | "foot" | "feet" => Some(format!("{val} ft = {:.2} m", val / 3.28084)),
                        "cm" => Some(format!("{val} cm = {:.2} in", val / 2.54)),
                        "in" | "inch" | "inches" => Some(format!("{val} in = {:.2} cm", val * 2.54)),
                        "kg" | "kilograms" => Some(format!("{val} kg = {:.2} lb", val * 2.20462)),
                        "lb" | "lbs" | "pound" | "pounds" => Some(format!("{val} lb = {:.2} kg", val / 2.20462)),
                        "l" | "liter" | "liters" | "litre" | "litres" => Some(format!("{val} L = {:.2} gal", val * 0.264172)),
                        "gal" | "gallon" | "gallons" => Some(format!("{val} gal = {:.2} L", val / 0.264172)),
                        _ => None,
                    };
                    if let Some(line) = conv {
                        results.push(line);
                    }
                }
                if results.is_empty() {
                    ee_uc.update(cx, |a, cx| a.parity_toast("UnitConverter: No convertible units found in message.", cx));
                    return;
                }
                let body = results.join("\n");
                let copy_val = body.clone();
                let ee_copy = ee_uc.clone();
                crate::actions::open_modal(
                    crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                        title: SharedString::from(format!("Unit Converter — {} Conversion(s)", results.len())),
                        subtitle: Some(SharedString::from(body)),
                        fields: Vec::new(),
                        choices: Vec::new(),
                        choice: None,
                        check: None,
                        submit: SharedString::from("Copy Conversions"),
                        danger: false,
                        preview: None,
                        width: 460.,
                        on_submit: Rc::new(move |a, _, _, cx| {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(copy_val.clone()));
                            a.parity_toast("Conversions copied to clipboard.", cx);
                        }),
                    }),
                    None,
                );
            }));
        }
        if !msg_content.is_empty() {
            // repeatMessages (exact label from src/plugins/repeatMessages/index.tsx:116)
            let ee_rep = e.clone();
            let content_rep = msg_content.clone();
            dc_items.push(context_menu::MenuItem::action("Repeat", Some(crate::icons::path("refresh")), move |_, _, cx| {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(content_rep.clone()));
                crate::darkcord::log::plugin("repeatMessages", format!("msg={} ready to repeat", id.0));
                ee_rep.update(cx, |a, cx| a.parity_toast("Message copied to repeat.", cx));
            }));
        }
        let ee_sd = e.clone();
        dc_items.push(context_menu::MenuItem::action("Silent Delete Placeholder", Some(crate::icons::path("chat/trash")), move |_, _, cx| {
            let placeholder = {
                let h = crate::darkcord::host().read();
                phoenix_darkcord::plugins::hooks::SilentDeletePlugin::placeholder(h.config())
            };
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(placeholder));
            crate::darkcord::log::plugin("silentDelete", format!("msg={} placeholder copied", id.0));
            ee_sd.update(cx, |a, cx| a.parity_toast("SilentDelete placeholder copied (edit before deleting).", cx));
        }));
        dc_items.push(context_menu::MenuItem::action("Copy Message ID", Some(crate::icons::path("id")), move |_, _, cx| {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(id.0.to_string()));
        }));
        dc_items.push(context_menu::MenuItem::Separator);

        let ee_plugins = e.clone();
        dc_items.push(context_menu::MenuItem::action("Open DARKCORD Plugins", Some(crate::icons::path("info")), move |_, _, cx| {
            ee_plugins.update(cx, |a, cx| {
                a.chat.menu = None;
                crate::ui::settings::open(a, cx);
                if let Some(s) = a.settings.as_mut() {
                    s.page = crate::ui::settings::Page::DarkcordPlugins;
                }
                cx.notify();
            });
        }));

        let ee_logs = e.clone();
        dc_items.push(context_menu::MenuItem::action("Open DARKCORD Logs & Console", Some(crate::icons::path("info")), move |_, _, cx| {
            ee_logs.update(cx, |a, cx| {
                a.chat.menu = None;
                crate::ui::settings::open(a, cx);
                if let Some(s) = a.settings.as_mut() {
                    s.page = crate::ui::settings::Page::DarkcordLogs;
                }
                cx.notify();
            });
        }));

        let ee_hide = e.clone();
        let is_media_hidden = phoenix_darkcord::plugins::hooks::HideAttachmentsPlugin::is_hidden(id.0);
        let hide_media_item = context_menu::MenuItem::action(
            if is_media_hidden { "Show Media" } else { "Hide Media" },
            Some(crate::icons::path("chat/eye-slash")),
            move |_, _, cx| {
                let now_hidden = phoenix_darkcord::plugins::hooks::HideAttachmentsPlugin::toggle(id.0);
                let msg_text = if now_hidden { "Hid media for this message" } else { "Shown media for this message" };
                crate::darkcord::log::plugin("hideAttachments", format!("msg={} hidden={}", id.0, now_hidden));
                ee_hide.update(cx, |a, cx| {
                    a.parity_toast(msg_text, cx);
                    cx.notify();
                });
            },
        );

        let ee_save = e.clone();
        let content_save = msg_content.clone();
        let save_media_item = context_menu::MenuItem::action("Save Media", Some(crate::icons::path("info")), move |_, _, cx| {
            let urls: Vec<&str> = content_save.split_whitespace().filter(|t| {
                let tl = t.to_ascii_lowercase();
                (tl.starts_with("http://") || tl.starts_with("https://"))
                    && (tl.contains(".png") || tl.contains(".jpg") || tl.contains(".jpeg") || tl.contains(".webp") || tl.contains(".gif") || tl.contains(".mp4") || tl.contains(".webm") || tl.contains(".mov") || tl.contains("cdn.discordapp.com") || tl.contains("media.discordapp.net"))
            }).collect();
            let msg_text = if urls.is_empty() {
                "SaveVideos: No media URLs found in message.".to_string()
            } else {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(urls.join("\n")));
                let owned: Vec<String> = urls.iter().map(|s| s.to_string()).collect();
                let dir = crate::darkcord::save_media_urls_to_disk(owned);
                crate::darkcord::log::plugin("SaveVideos", format!("downloading {} media URL(s) to {:?}", urls.len(), dir));
                format!("Downloading {} media file(s) to saved-media/", urls.len())
            };
            ee_save.update(cx, |a, cx| a.parity_toast(msg_text, cx));
        });

        let ee_gif = e.clone();
        let content_gif = msg_content.clone();
        dc_items.push(context_menu::MenuItem::action("Convert to GIF", Some(crate::icons::path("info")), move |_, _, cx| {
            let maybe_media = content_gif.split_whitespace().find(|t| {
                let tl = t.to_ascii_lowercase();
                (tl.starts_with("http://") || tl.starts_with("https://"))
                    && (tl.contains(".png") || tl.contains(".jpg") || tl.contains(".jpeg") || tl.contains(".webp") || tl.contains(".mp4") || tl.contains(".webm") || tl.contains(".mov"))
            });
            let msg_text = match maybe_media {
                Some(u) => {
                    let out = crate::darkcord::convert_media_url_to_gif(u.to_string());
                    crate::darkcord::log::plugin("gifConvertor", format!("ffmpeg converting {u} -> {:?}", out));
                    "gifConvertor: Converting via ffmpeg -> converted-gifs/".to_string()
                }
                None => "gifConvertor: No image or video URL found in message.".to_string(),
            };
            ee_gif.update(cx, |a, cx| a.parity_toast(msg_text, cx));
        }));

        let ee_rev_top = e.clone();
        let content_rev_top = msg_content.clone();
        let rev_top_item = context_menu::MenuItem::action("Reverse Image Search", Some(crate::icons::path("search")), move |_, _, cx| {
            let maybe_url = content_rev_top.split_whitespace().find(|t| {
                let tl = t.to_ascii_lowercase();
                (tl.starts_with("http://") || tl.starts_with("https://"))
                    && (tl.contains(".png") || tl.contains(".jpg") || tl.contains(".jpeg") || tl.contains(".webp") || tl.contains(".gif") || tl.contains("cdn.discordapp.com"))
            });
            let msg_text = match maybe_url {
                Some(u) => {
                    let encoded: String = u.bytes().flat_map(|b| {
                        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
                            vec![b as char]
                        } else {
                            format!("%{b:02X}").chars().collect()
                        }
                    }).collect();
                    let lens = format!("https://lens.google.com/uploadbyurl?url={encoded}");
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(lens));
                    crate::darkcord::log::plugin("reverseImageSearch", format!("copied Lens URL for {u}"));
                    "Reverse Image Search URL copied!".to_string()
                }
                None => "ReverseImageSearch: No image URL found in message.".to_string(),
            };
            ee_rev_top.update(cx, |a, cx| a.parity_toast(msg_text, cx));
        });

        items.push(context_menu::MenuItem::Separator);
        if let Some(check_item) = check_link_item {
            items.push(check_item);
        }
        items.push(rev_top_item);
        items.push(hide_media_item);
        items.push(save_media_item);
        // hideMessages (exact label from src/plugins/hideMessages/index.tsx:62)
        {
            let hm_id = id.0.to_string();
            let hm_ch = msg_channel_id.map(|c| c.0.to_string()).unwrap_or_default();
            let ee_hm = e.clone();
            items.push(context_menu::MenuItem::action("Hide", Some(crate::icons::path("chat/eye-slash")), move |_, _, cx| {
                let mut host = crate::darkcord::host().write();
                let mut list = host.config().get_string_list("hideMessages", "hidden_ids");
                if !list.iter().any(|s| s == &hm_id) {
                    list.push(hm_id.clone());
                    host.config_mut().set_value("hideMessages", "hidden_ids", serde_json::json!(list));
                }
                host.set_enabled("hideMessages", true);
                let _ = host.save_config();
                drop(host);
                crate::darkcord::log::plugin("hideMessages", format!("hid message {hm_id} in channel {hm_ch}"));
                ee_hm.update(cx, |a, cx| a.parity_toast("Message added to hidden list.", cx));
            }));
        }
        // translatePlus (exact label from src/plugins/translatePlus/index.tsx:39)
        {
            let tr_text = msg_content.clone();
            let tr_lang = crate::darkcord::host().read().config().get_str("translatePlus", "targetLanguage", "en");
            let ee_tr = e.clone();
            items.push(context_menu::MenuItem::action("Translate", Some(crate::icons::path("compass")), move |_, _, cx| {
                if tr_text.trim().is_empty() {
                    ee_tr.update(cx, |a, cx| a.parity_toast("Translate: No text content in message.", cx));
                    return;
                }
                let encoded: String = tr_text.bytes().flat_map(|b| {
                    if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
                        vec![b as char]
                    } else {
                        format!("%{b:02X}").chars().collect()
                    }
                }).collect();
                let lang = if tr_lang.trim().is_empty() { "en".to_string() } else { tr_lang.clone() };
                let url = format!("https://translate.google.com/?sl=auto&tl={lang}&text={encoded}&op=translate");
                let ee_copy = ee_tr.clone();
                let preview = if tr_text.chars().count() > 280 { format!("{}...", tr_text.chars().take(280).collect::<String>()) } else { tr_text.clone() };
                crate::actions::open_modal(
                    crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                        title: SharedString::from(format!("Translate ({lang})")),
                        subtitle: Some(SharedString::from(format!("Original:\n{preview}\n\nGoogle Translate URL:\n{url}"))),
                        fields: Vec::new(),
                        choices: Vec::new(),
                        choice: None,
                        check: None,
                        submit: SharedString::from("Copy Translate URL"),
                        danger: false,
                        preview: None,
                        width: 560.,
                        on_submit: Rc::new(move |a, _, _, cx| {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(url.clone()));
                            a.parity_toast("Google Translate URL copied to clipboard.", cx);
                        }),
                    }),
                    None,
                );
            }));
        }
        // viewRawVariant (exact label from src/plugins/viewRawVariant/index.tsx:107,130)
        {
            let raw_msg_id = id.0.to_string();
            let raw_msg_json = serde_json::to_string_pretty(&serde_json::json!({
                "id": raw_msg_id,
                "channel_id": msg_channel_id.map(|c| c.0.to_string()),
                "guild_id": msg_guild_id.map(|g| g.0.to_string()),
                "author": msg_author_name,
                "content": msg_content,
            })).unwrap_or_default();
            let ee_vrv = e.clone();
            items.push(context_menu::MenuItem::action("View Raw Variant", Some(crate::icons::path("file")), move |_, _, _| {
                let copy_val = raw_msg_json.clone();
                let ee_copy = ee_vrv.clone();
                crate::actions::open_modal(
                    crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                        title: SharedString::from(format!("Raw Message — {raw_msg_id}")),
                        subtitle: Some(SharedString::from(raw_msg_json.clone())),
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
                            a.parity_toast("Raw message JSON copied to clipboard.", cx);
                        }),
                    }),
                    None,
                );
            }));
        }
        // openInMpv (exact label from src/plugins/openInMpv/index.tsx:110)
        {
            let mpv_content = msg_content.clone();
            let ee_mpv = e.clone();
            items.push(context_menu::MenuItem::action("Open in mpv", Some(crate::icons::path("play")), move |_, _, cx| {
                let maybe_url = mpv_content.split_whitespace().find(|t| t.starts_with("http://") || t.starts_with("https://"));
                let msg_text = match maybe_url {
                    Some(u) => {
                        let cmd = format!("mpv \"{u}\"");
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(cmd));
                        crate::darkcord::log::plugin("openInMpv", format!("copied mpv command for {u}"));
                        "Copied mpv launch command to clipboard.".to_string()
                    }
                    None => "Open in mpv: No media URL found in message.".to_string(),
                };
                ee_mpv.update(cx, |a, cx| a.parity_toast(msg_text, cx));
            }));
        }
        // tiktokTTS (exact label from src/plugins/tiktokTTS/index.ts:186)
        {
            let tts_text = msg_content.clone();
            let ee_tts = e.clone();
            items.push(context_menu::MenuItem::action("Play TikTok TTS", Some(crate::icons::path("speaker")), move |_, _, cx| {
                if tts_text.trim().is_empty() {
                    ee_tts.update(cx, |a, cx| a.parity_toast("TikTok TTS: message has no text.", cx));
                    return;
                }
                let dir = crate::darkcord::darkcord_data_dir();
                let _ = std::fs::create_dir_all(&dir);
                let voice = crate::darkcord::host().read().config().get_str("tiktokTTS", "voice", "en_us_001");
                let _ = std::fs::write(
                    dir.join("tiktok_tts_last.json"),
                    serde_json::to_string_pretty(&serde_json::json!({ "voice": voice, "text": tts_text })).unwrap_or_default(),
                );
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(tts_text.clone()));
                crate::darkcord::log::plugin("tiktokTTS", format!("queued TTS ({voice})"));
                ee_tts.update(cx, |a, cx| a.parity_toast(format!("TikTok TTS queued ({voice})."), cx));
            }));
        }
        // showMessageEmbeds (exact labels from src/plugins/showMessageEmbeds/index.tsx:47,55)
        {
            let sme_id = id.0.to_string();
            let is_shown = crate::darkcord::host()
                .read()
                .config()
                .get_string_list("showMessageEmbeds", "shown_ids")
                .iter()
                .any(|s| s == &sme_id);
            let ee_sme = e.clone();
            items.push(context_menu::MenuItem::action(
                if is_shown { "Remove Embed" } else { "Show Embed" },
                Some(crate::icons::path("chat/eye")),
                move |_, _, cx| {
                    let mut host = crate::darkcord::host().write();
                    let mut list = host.config().get_string_list("showMessageEmbeds", "shown_ids");
                    let added = if let Some(pos) = list.iter().position(|s| s == &sme_id) {
                        list.remove(pos);
                        false
                    } else {
                        list.push(sme_id.clone());
                        true
                    };
                    host.config_mut().set_value("showMessageEmbeds", "shown_ids", serde_json::json!(list));
                    host.set_enabled("showMessageEmbeds", true);
                    let _ = host.save_config();
                    drop(host);
                    let msg = if added { "Message embed enabled." } else { "Message embed removed." };
                    ee_sme.update(cx, |a, cx| a.parity_toast(msg, cx));
                },
            ));
        }
        // copyStickerLinks (exact label from src/plugins/copyStickerLinks/index.tsx:46)
        {
            let csl_content = msg_content.clone();
            let ee_csl = e.clone();
            items.push(context_menu::MenuItem::action("Copy Link", Some(crate::icons::path("chat/link")), move |_, _, cx| {
                let maybe_url = csl_content.split_whitespace().find(|t| {
                    let tl = t.to_ascii_lowercase();
                    (tl.starts_with("http://") || tl.starts_with("https://"))
                        && (tl.contains("sticker") || tl.contains("cdn.discordapp.com") || tl.contains("media.discordapp.net"))
                });
                let msg_text = match maybe_url {
                    Some(u) => {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(u.to_string()));
                        "Sticker/media link copied to clipboard.".to_string()
                    }
                    None => "CopyStickerLinks: No sticker or media URL found.".to_string(),
                };
                ee_csl.update(cx, |a, cx| a.parity_toast(msg_text, cx));
            }));
        }
        // darkcordAI (exact label from src/darkcordplugins/darkcordAI/index.tsx:1210)
        {
            let ai_ctx = msg_content.clone();
            let ee_ai = e.clone();
            items.push(context_menu::MenuItem::action("Ask Darkcord AI", Some(crate::icons::path("picker/sparkle")), move |_, _, _| {
                let ctx_save = ai_ctx.clone();
                let ee_go = ee_ai.clone();
                crate::actions::open_modal(
                    crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                        title: SharedString::from("Ask Darkcord AI"),
                        subtitle: Some(SharedString::from("Enter a prompt about this message (saves context & copies prompt).")),
                        fields: vec![crate::ui::modals::Field::new(
                            SharedString::from("Prompt"),
                            SharedString::from("Summarize or reply to this message..."),
                            String::new(),
                        ).rows(3)],
                        choices: Vec::new(),
                        choice: None,
                        check: None,
                        submit: SharedString::from("Queue Prompt"),
                        danger: false,
                        preview: None,
                        width: 480.,
                        on_submit: Rc::new(move |a, vals, _, cx| {
                            let prompt = vals.first().map(|s| s.trim().to_string()).unwrap_or_default();
                            let dir = crate::darkcord::darkcord_data_dir();
                            let _ = std::fs::create_dir_all(&dir);
                            let payload = serde_json::json!({ "prompt": prompt, "message": ctx_save });
                            let _ = std::fs::write(dir.join("darkcord_ai_last.json"), serde_json::to_string_pretty(&payload).unwrap_or_default());
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(format!("{prompt}\n\nMessage: {ctx_save}")));
                            a.parity_toast("Saved & copied Darkcord AI prompt.", cx);
                        }),
                    }),
                    None,
                );
            }));
        }
        // gifMaker (exact label from src/plugins/gifMaker/index.tsx:100,121)
        {
            let gm_content = msg_content.clone();
            let ee_gm = e.clone();
            items.push(context_menu::MenuItem::action("Make GIF", Some(crate::icons::path("image-plus")), move |_, _, cx| {
                let maybe_url = gm_content.split_whitespace().find(|t| t.starts_with("http://") || t.starts_with("https://"));
                let msg_text = match maybe_url {
                    Some(u) => {
                        let gif_url = crate::darkcord::convert_media_url_to_gif(u.to_string()).display().to_string();
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(gif_url));
                        "Converted media URL to GIF link & copied!".to_string()
                    }
                    None => "Make GIF: No media URL found in message.".to_string(),
                };
                ee_gm.update(cx, |a, cx| a.parity_toast(msg_text, cx));
            }));
        }
        // expressionCloner (exact label from src/plugins/expressionCloner/index.tsx:326)
        {
            let ec_content = msg_content.clone();
            let ec_id = id.0.to_string();
            let ee_ec = e.clone();
            items.push(context_menu::MenuItem::action("Clone Emoji", Some(crate::icons::path("chat/sticker-small")), move |_, _, cx| {
                let dir = crate::darkcord::darkcord_data_dir().join("cloned-expressions");
                let _ = std::fs::create_dir_all(&dir);
                let _ = std::fs::write(
                    dir.join(format!("{ec_id}.json")),
                    serde_json::to_string_pretty(&serde_json::json!({ "message_id": ec_id, "content": ec_content })).unwrap_or_default(),
                );
                ee_ec.update(cx, |a, cx| a.parity_toast("Saved expression clone manifest.", cx));
            }));
        }
        // expressionManager (exact label from src/plugins/expressionManager/stickers.tsx:265)
        {
            let em_content = msg_content.clone();
            let ee_em = e.clone();
            items.push(context_menu::MenuItem::action("Copy Sticker Link", Some(crate::icons::path("chat/sticker-small")), move |_, _, cx| {
                let maybe_url = em_content.split_whitespace().find(|t| t.starts_with("http://") || t.starts_with("https://"));
                match maybe_url {
                    Some(u) => {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(u.to_string()));
                        ee_em.update(cx, |a, cx| a.parity_toast("Copied Sticker Link.", cx));
                    }
                    None => ee_em.update(cx, |a, cx| a.parity_toast("No sticker link found in message.", cx)),
                }
            }));
        }
        // stickerBlocker (exact label from src/plugins/stickerBlocker/index.tsx:105)
        {
            let sb_id = id.0.to_string();
            let is_blk = crate::darkcord::host()
                .read()
                .config()
                .get_string_list("stickerBlocker", "blocked")
                .iter()
                .any(|s| s == &sb_id);
            let ee_sb = e.clone();
            items.push(context_menu::MenuItem::action(
                if is_blk { "Unblock Sticker" } else { "Block Sticker" },
                Some(crate::icons::path("chat/sticker-small")),
                move |_, _, cx| {
                    let mut host = crate::darkcord::host().write();
                    let mut list = host.config().get_string_list("stickerBlocker", "blocked");
                    let added = if let Some(pos) = list.iter().position(|s| s == &sb_id) {
                        list.remove(pos);
                        false
                    } else {
                        list.push(sb_id.clone());
                        true
                    };
                    host.config_mut().set_value("stickerBlocker", "blocked", serde_json::json!(list));
                    host.set_enabled("stickerBlocker", true);
                    let _ = host.save_config();
                    drop(host);
                    ee_sb.update(cx, |a, cx| a.parity_toast(if added { "Sticker blocked." } else { "Sticker unblocked." }, cx));
                },
            ));
        }
        // fastPFP (exact labels from src/darkcordplugins/fastPFP/index.tsx:51,59)
        {
            let fp_c1 = msg_content.clone();
            let fp_c2 = msg_content.clone();
            let ee_pfp = e.clone();
            let ee_ban = e.clone();
            items.push(context_menu::MenuItem::action("Add To PFP", Some(crate::icons::path("image")), move |_, _, cx| {
                if let Some(u) = fp_c1.split_whitespace().find(|t| t.starts_with("http://") || t.starts_with("https://")) {
                    let mut host = crate::darkcord::host().write();
                    let mut list = host.config().get_string_list("fastPFP", "pfps");
                    if !list.iter().any(|s| s == u) { list.push(u.to_string()); }
                    host.config_mut().set_value("fastPFP", "pfps", serde_json::json!(list));
                    let _ = host.save_config();
                    drop(host);
                    ee_pfp.update(cx, |a, cx| a.parity_toast("Added image URL to FastPFP list.", cx));
                } else {
                    ee_pfp.update(cx, |a, cx| a.parity_toast("FastPFP: No image URL in message.", cx));
                }
            }));
            items.push(context_menu::MenuItem::action("Add To Banner", Some(crate::icons::path("image")), move |_, _, cx| {
                if let Some(u) = fp_c2.split_whitespace().find(|t| t.starts_with("http://") || t.starts_with("https://")) {
                    let mut host = crate::darkcord::host().write();
                    let mut list = host.config().get_string_list("fastPFP", "banners");
                    if !list.iter().any(|s| s == u) { list.push(u.to_string()); }
                    host.config_mut().set_value("fastPFP", "banners", serde_json::json!(list));
                    let _ = host.save_config();
                    drop(host);
                    ee_ban.update(cx, |a, cx| a.parity_toast("Added image URL to FastPFP banners.", cx));
                } else {
                    ee_ban.update(cx, |a, cx| a.parity_toast("FastPFP: No image URL in message.", cx));
                }
            }));
        }
        // fileUpload (exact label from src/plugins/fileUpload/index.tsx:239)
        {
            let fu_c = msg_content.clone();
            let ee_fu = e.clone();
            items.push(context_menu::MenuItem::action("Upload to Host", Some(crate::icons::path("attach/file-up")), move |_, _, cx| {
                let maybe_url = fu_c.split_whitespace().find(|t| t.starts_with("http://") || t.starts_with("https://"));
                if let Some(u) = maybe_url {
                    let dir = crate::darkcord::darkcord_data_dir();
                    let _ = std::fs::create_dir_all(&dir);
                    let _ = std::fs::write(
                        dir.join("upload_queue.json"),
                        serde_json::to_string_pretty(&serde_json::json!({ "url": u })).unwrap_or_default(),
                    );
                    ee_fu.update(cx, |a, cx| a.parity_toast("Queued URL for Upload to Host.", cx));
                } else {
                    ee_fu.update(cx, |a, cx| a.parity_toast("Upload to Host: No URL found in message.", cx));
                }
            }));
        }
        // remix (exact label from src/plugins/remix/index.tsx:28)
        {
            let rx_c = msg_content.clone();
            let ee_rx = e.clone();
            items.push(context_menu::MenuItem::action("Remix", Some(crate::icons::path("palette")), move |_, _, _| {
                let src_url = rx_c.split_whitespace().find(|t| t.starts_with("http://") || t.starts_with("https://")).unwrap_or("").to_string();
                let ee_go = ee_rx.clone();
                crate::actions::open_modal(
                    crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                        title: SharedString::from("Remix"),
                        subtitle: Some(SharedString::from("Add a caption to save a Remix draft for this media.")),
                        fields: vec![
                            crate::ui::modals::Field::new(SharedString::from("Media URL"), SharedString::from("https://..."), src_url),
                            crate::ui::modals::Field::new(SharedString::from("Caption"), SharedString::from("Remix caption..."), String::new()),
                        ],
                        choices: Vec::new(),
                        choice: None,
                        check: None,
                        submit: SharedString::from("Save Remix"),
                        danger: false,
                        preview: None,
                        width: 480.,
                        on_submit: Rc::new(move |a, vals, _, cx| {
                            let url = vals.first().cloned().unwrap_or_default();
                            let cap = vals.get(1).cloned().unwrap_or_default();
                            let dir = crate::darkcord::darkcord_data_dir();
                            let _ = std::fs::create_dir_all(&dir);
                            let _ = std::fs::write(
                                dir.join("remixes.json"),
                                serde_json::to_string_pretty(&serde_json::json!({ "url": url, "caption": cap })).unwrap_or_default(),
                            );
                            a.parity_toast("Saved Remix draft.", cx);
                        }),
                    }),
                    None,
                );
            }));
        }
        // unsuppressEmbeds
        {
            let ue_id = id.0.to_string();
            let ee_ue = e.clone();
            items.push(context_menu::MenuItem::action("Unsuppress Embeds", Some(crate::icons::path("chat/eye")), move |_, _, cx| {
                let mut host = crate::darkcord::host().write();
                let mut list = host.config().get_string_list("showMessageEmbeds", "shown_ids");
                if !list.iter().any(|s| s == &ue_id) {
                    list.push(ue_id.clone());
                    host.config_mut().set_value("showMessageEmbeds", "shown_ids", serde_json::json!(list));
                }
                host.set_enabled("unsuppressEmbeds", true);
                let _ = host.save_config();
                drop(host);
                ee_ue.update(cx, |a, cx| a.parity_toast("Embeds unsuppressed for message.", cx));
            }));
        }
        items.push(context_menu::MenuItem::submenu_with_icon("DARKCORD Tools", "shield", dc_items));
        items
    }

    fn menu_view_reactions(&mut self, ch: crate::model::Id, id: crate::model::Id, cx: &mut Context<Self>) {
        self.open_reactions(ch, id, 0, cx)
    }

    fn menu_bookmark(&mut self, ch: crate::model::Id, id: crate::model::Id, cx: &mut Context<Self>) {
        self.save_message(ch, id, cx)
    }

    fn menu_custom_reminder(&mut self, ch: crate::model::Id, id: crate::model::Id, cx: &mut Context<Self>) {
        self.open_custom_reminder(ch, id, cx)
    }

    fn menu_configure(&mut self, guild: crate::model::Id, cx: &mut Context<Self>) {
        self.open_server_settings(guild, crate::ui::modals::server_settings::section_index("menu.gs.engagement"), cx)
    }

    fn menu_speaking(ch: crate::model::Id, id: crate::model::Id) -> bool {
        crate::tts::speaking(ch, id)
    }

    fn menu_toggle_speak(&mut self, ch: crate::model::Id, id: crate::model::Id, cx: &mut Context<Self>) {
        crate::tts::toggle_message(self, ch, id, cx)
    }

    fn menu_remove_reactions(&mut self, ch: crate::model::Id, id: crate::model::Id, emoji: Option<crate::model::Reaction>, cx: &mut Context<Self>) {
        self.remove_reactions(ch, id, emoji, cx)
    }

    fn menu_poll_open(id: crate::model::Id) -> bool {
        crate::commands::store::get(id).and_then(|p| p.poll.clone()).is_some_and(|p| !p.ended(chrono::Utc::now().timestamp()))
    }

    fn menu_has_reminder(id: crate::model::Id) -> bool {
        phoenix_actions::reminders::list().iter().any(|m| m.id == id)
    }

    fn menu_complete_reminder(&mut self, ch: crate::model::Id, id: crate::model::Id, cx: &mut Context<Self>) {
        self.clear_reminder(ch, id, cx)
    }

    fn menu_end_poll(&mut self, ch: crate::model::Id, id: crate::model::Id, cx: &mut Context<Self>) {
        let before = crate::commands::store::get(id).and_then(|p| p.poll.clone());
        crate::commands::store::update_poll(id, |p| p.finalized = true);
        self.refresh_message(ch, id);
        self.parity_request(crate::commands::ParityRequest::EndPoll { channel: ch, message: id }, cx, move |a, res, cx| {
            if let Err(e) = res {
                if let Some(old) = before {
                    crate::commands::store::update_poll(id, |p| *p = old);
                }
                a.refresh_message(ch, id);
                a.parity_toast(e.0, cx);
            }
        });
        cx.notify();
    }
}

impl ThreadHost for PhoenixApp {
    fn thread_set_followed(&mut self, thread: crate::model::Id, follow: bool, cx: &mut Context<Self>) {
        if follow {
            self.join_thread(thread, crate::actions::thread::Place::ForumToolbar, cx);
        } else {
            self.leave_thread(thread, crate::actions::thread::Place::ForumToolbar, cx);
        }
    }

    fn thread_bell(thread: crate::model::Id, at: gpui::Point<gpui::Pixels>, window: &mut Window) {
        crate::ui::nav_menus::toggle_bell(thread, at, window)
    }

    fn thread_more(thread: crate::model::Id, at: gpui::Point<gpui::Pixels>, window: &mut Window) {
        crate::ui::thread_menu::open_at(thread, crate::actions::thread::Place::Sidebar, at, window)
    }
}

impl phoenix_chat_ui::summaries::SummariesHost for PhoenixApp {
    fn summaries_channel_nsfw(&self, channel: crate::model::Id) -> bool {
        self.nav.extras.get(&channel).is_some_and(|e| e.nsfw)
    }
}

impl phoenix_chat_ui::bars::BarsHost for PhoenixApp {
    fn bar_mark_read(&mut self, cx: &mut Context<Self>) {
        PhoenixApp::mark_channel_read(self, cx)
    }

}

pub fn pins_popout(app: &PhoenixApp, cx: &mut Context<PhoenixApp>) -> Option<AnyElement> {
    crate::ui::inbox::pins_popout(app, cx)
}

pub fn track_drop(el: gpui::Stateful<Div>, zone: Zone) -> gpui::Stateful<Div> {
    phoenix_chat_ui::panels_view::track_drop::<PhoenixApp>(el, zone)
}

pub fn drop_ended() {
    super::file_drop::ended();
}

impl ChatPanelsHost for PhoenixApp {
    fn pan_author_name(&self, m: &Message, size: f32) -> AnyElement {
        let u = self.users.get(&m.author);
        let author_name: SharedString = m
            .author_nick
            .clone()
            .or_else(|| self.member_nick(m.author))
            .or_else(|| u.map(|u| u.display_name.clone()))
            .unwrap_or_else(|| crate::t!("common.unknown"));
        let (role_color, role_gradient) = self.author_role_style(m.author);
        crate::fonts::styled_name(div().text_size(z(size)).font_weight(FontWeight::MEDIUM).text_color(crate::theme::role_color(role_color)), u, false)
            .child(crate::fonts::role_name_text(author_name, u, size, self.sel.guild.is_some(), role_gradient, false))
            .into_any_element()
    }

    fn pan_confirm_delete(&mut self, cx: &mut Context<Self>) {
        self.confirm_delete(cx)
    }

    fn pan_forum_reaction(r: &crate::model::Reaction, thread: crate::model::Id, msg: crate::model::Id, cx: &mut Context<Self>) -> AnyElement {
        crate::ui::forum::card_reaction(r, false, thread, Some(msg), cx).into_any_element()
    }

    fn pan_default_emoji_token(id: Option<crate::model::Id>, name: &str) -> String {
        crate::ui::forum::default_emoji_token(id, name)
    }

    fn pan_drop_title(&self, channel: crate::model::Id, zone: Zone, cx: &gpui::App) -> Option<SharedString> {
        super::file_drop::title(self, channel, zone, cx)
    }

    fn pan_drag_moved(zone: Zone, inside: bool, shift: bool) -> bool {
        super::file_drop::drag_moved(zone, inside, shift)
    }

    fn pan_drag_start(zone: Zone) -> Option<std::time::Instant> {
        super::file_drop::drag_start(zone)
    }

    fn pan_shift_held() -> bool {
        super::file_drop::shift_held()
    }

    fn pan_drop_ended() {
        super::file_drop::ended()
    }
}
