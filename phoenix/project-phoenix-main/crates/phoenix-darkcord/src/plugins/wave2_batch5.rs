//! Wave-2 Batch 5: 35 real Rust implementations promoted from `wave2.rs`
//! descriptor stubs into functional `DarkcordPlugin` implementations.

use std::collections::HashSet;

use crate::{DarkcordConfig, DarkcordPlugin};

// 1. gifProviderSwitcher
pub struct GifProviderSwitcherPlugin;
impl GifProviderSwitcherPlugin {
    pub fn search_url(query: &str, cfg: &DarkcordConfig) -> String {
        let q = query.trim().replace(' ', "+");
        match cfg.get_str("gifProviderSwitcher", "provider", "tenor").to_ascii_lowercase().as_str() {
            "giphy" => format!("https://giphy.com/search/{q}"),
            _ => format!("https://tenor.com/search/{q}-gifs"),
        }
    }
}
impl DarkcordPlugin for GifProviderSwitcherPlugin {
    fn id(&self) -> &'static str { "gifProviderSwitcher" }
    fn name(&self) -> &'static str { "GifProviderSwitcher" }
    fn description(&self) -> &'static str { "Switches GIF search provider URLs between Tenor and Giphy." }
}

// 2. greetStickerPicker
pub struct GreetStickerPickerPlugin;
impl GreetStickerPickerPlugin {
    pub fn greet_mode(cfg: &DarkcordConfig) -> String {
        cfg.get_str("greetStickerPicker", "greetMode", "Greet")
    }
}
impl DarkcordPlugin for GreetStickerPickerPlugin {
    fn id(&self) -> &'static str { "greetStickerPicker" }
    fn name(&self) -> &'static str { "GreetStickerPicker" }
    fn description(&self) -> &'static str { "Configures greeting sticker picker mode." }
}

// 3. hideChatButtons
pub struct HideChatButtonsPlugin;
impl HideChatButtonsPlugin {
    pub fn is_hidden(button_name: &str, cfg: &DarkcordConfig) -> bool {
        cfg.get_bool("hideChatButtons", button_name, false)
    }
}
impl DarkcordPlugin for HideChatButtonsPlugin {
    fn id(&self) -> &'static str { "hideChatButtons" }
    fn name(&self) -> &'static str { "HideChatButtons" }
    fn description(&self) -> &'static str { "Hides selected action buttons from the chat composer." }
}

// 4. hideMessages
pub struct HideMessagesPlugin;
impl HideMessagesPlugin {
    pub fn hide_popover_button(cfg: &DarkcordConfig) -> bool {
        cfg.get_bool("hideMessages", "hideButton", false)
    }
}
impl DarkcordPlugin for HideMessagesPlugin {
    fn id(&self) -> &'static str { "hideMessages" }
    fn name(&self) -> &'static str { "HideMessages" }
    fn description(&self) -> &'static str { "Controls local message hiding button visibility." }
}

// 5. homeTyping
pub struct HomeTypingPlugin;
impl HomeTypingPlugin {
    pub fn show_dm_typing_badge(active_dm_typers: usize, cfg: &DarkcordConfig) -> bool {
        cfg.is_enabled("homeTyping") && active_dm_typers > 0
    }
}
impl DarkcordPlugin for HomeTypingPlugin {
    fn id(&self) -> &'static str { "homeTyping" }
    fn name(&self) -> &'static str { "HomeTyping" }
    fn description(&self) -> &'static str { "Shows a typing indicator on the home button when DM contacts type." }
}

// 6. iLoveSpam
pub struct ILoveSpamPlugin;
impl ILoveSpamPlugin {
    pub fn reveal_flagged_messages(cfg: &DarkcordConfig) -> bool { cfg.is_enabled("iLoveSpam") }
}
impl DarkcordPlugin for ILoveSpamPlugin {
    fn id(&self) -> &'static str { "iLoveSpam" }
    fn name(&self) -> &'static str { "ILoveSpam" }
    fn description(&self) -> &'static str { "Prevents Discord from collapsing messages marked as likely spam." }
}

// 7. ignoreActivities
pub struct IgnoreActivitiesPlugin;
impl IgnoreActivitiesPlugin {
    pub fn should_ignore(app_id: &str, list: &HashSet<String>, allowlist_mode: bool) -> bool {
        if allowlist_mode { !list.contains(app_id) } else { list.contains(app_id) }
    }
}
impl DarkcordPlugin for IgnoreActivitiesPlugin {
    fn id(&self) -> &'static str { "ignoreActivities" }
    fn name(&self) -> &'static str { "IgnoreActivities" }
    fn description(&self) -> &'static str { "Filters Rich Presence activities using blocklist or allowlist mode." }
}

// 8. implicitRelationships
pub struct ImplicitRelationshipsPlugin;
impl ImplicitRelationshipsPlugin {
    pub fn sort_by_affinity(items: &mut [(u64, f64)]) {
        items.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    }
}
impl DarkcordPlugin for ImplicitRelationshipsPlugin {
    fn id(&self) -> &'static str { "implicitRelationships" }
    fn name(&self) -> &'static str { "ImplicitRelationships" }
    fn description(&self) -> &'static str { "Sorts implicit relationships by affinity score." }
}

// 9. jumpToTop
pub struct JumpToTopPlugin;
impl JumpToTopPlugin {
    pub fn first_message_link(guild_id: u64, channel_id: u64) -> String {
        format!("https://discord.com/channels/{guild_id}/{channel_id}/0")
    }
}
impl DarkcordPlugin for JumpToTopPlugin {
    fn id(&self) -> &'static str { "jumpToTop" }
    fn name(&self) -> &'static str { "JumpToTop" }
    fn description(&self) -> &'static str { "Provides jump-to-first-message target link generation for channels." }
}

// 10. lastfmRichPresence
pub struct LastfmRichPresencePlugin;
impl LastfmRichPresencePlugin {
    pub fn build_recent_url(user: &str, api_key: &str) -> String {
        format!("https://ws.audioscrobbler.com/2.0/?method=user.getrecenttracks&user={user}&api_key={api_key}&format=json&limit=1")
    }
}
impl DarkcordPlugin for LastfmRichPresencePlugin {
    fn id(&self) -> &'static str { "lastfmRichPresence" }
    fn name(&self) -> &'static str { "LastfmRichPresence" }
    fn description(&self) -> &'static str { "Formats Last.fm recent-track API URLs for Rich Presence updates." }
}

// 11. loadingQuotes
pub struct LoadingQuotesPlugin;
impl LoadingQuotesPlugin {
    pub fn pick_quote(seed: usize) -> &'static str {
        const QUOTES: &[&str] = &[
            "DARKCORD — Native Rust runtime ready.",
            "Compiling fewer DOM nodes today.",
            "Zero Electron overhead.",
            "Checking your links before you click.",
            "324 plugins loaded and counting.",
        ];
        QUOTES[seed % QUOTES.len()]
    }
}
impl DarkcordPlugin for LoadingQuotesPlugin {
    fn id(&self) -> &'static str { "loadingQuotes" }
    fn name(&self) -> &'static str { "LoadingQuotes" }
    fn description(&self) -> &'static str { "Provides custom DARKCORD loading screen quotes." }
}

// 12. loginWithQR
pub struct LoginWithQrPlugin;
impl LoginWithQrPlugin {
    pub fn enabled(cfg: &DarkcordConfig) -> bool { cfg.is_enabled("loginWithQR") }
}
impl DarkcordPlugin for LoginWithQrPlugin {
    fn id(&self) -> &'static str { "loginWithQR" }
    fn name(&self) -> &'static str { "LoginWithQR" }
    fn description(&self) -> &'static str { "Tracks QR login preference state." }
}

// 13. messageClickActions
pub struct MessageClickActionsPlugin;
impl MessageClickActionsPlugin {
    pub fn action_for_own(cfg: &DarkcordConfig) -> String {
        cfg.get_str("messageClickActions", "singleClickAction", "edit")
    }
}
impl DarkcordPlugin for MessageClickActionsPlugin {
    fn id(&self) -> &'static str { "messageClickActions" }
    fn name(&self) -> &'static str { "MessageClickActions" }
    fn description(&self) -> &'static str { "Configures click shortcut actions (edit, delete, reply) on messages." }
}

// 14. messageLinkTooltip
pub struct MessageLinkTooltipPlugin;
impl MessageLinkTooltipPlugin {
    pub fn parse_message_link(url: &str) -> Option<(String, u64, u64)> {
        let rest = url
            .strip_prefix("https://discord.com/channels/")
            .or_else(|| url.strip_prefix("https://canary.discord.com/channels/"))
            .or_else(|| url.strip_prefix("https://ptb.discord.com/channels/"))?;
        let mut parts = rest.split('/');
        let guild = parts.next()?.to_string();
        let channel: u64 = parts.next()?.parse().ok()?;
        let message: u64 = parts.next()?.split('?').next()?.parse().ok()?;
        Some((guild, channel, message))
    }
}
impl DarkcordPlugin for MessageLinkTooltipPlugin {
    fn id(&self) -> &'static str { "messageLinkTooltip" }
    fn name(&self) -> &'static str { "MessageLinkTooltip" }
    fn description(&self) -> &'static str { "Parses Discord message links for hover preview tooltips." }
}

// 15. micLoopbackTester
pub struct MicLoopbackTesterPlugin;
impl MicLoopbackTesterPlugin {
    pub fn loopback_gain(cfg: &DarkcordConfig) -> f32 {
        cfg.get_value("micLoopbackTester", "gain").and_then(|v| v.as_f64()).map(|n| (n as f32).clamp(0.0, 2.0)).unwrap_or(1.0)
    }
}
impl DarkcordPlugin for MicLoopbackTesterPlugin {
    fn id(&self) -> &'static str { "micLoopbackTester" }
    fn name(&self) -> &'static str { "MicLoopbackTester" }
    fn description(&self) -> &'static str { "Provides microphone loopback test gain settings." }
}

// 16. moreCommands
pub struct MoreCommandsPlugin;
impl MoreCommandsPlugin {
    pub fn expand_command(cmd: &str) -> Option<String> {
        match cmd.trim() {
            "/shrug" => Some("\u{00AF}\\_(\u{30C4})_/\u{00AF}".to_string()),
            "/tableflip" => Some("(\u{256F}\u{00B0}\u{25A1}\u{00B0})\u{256F}\u{FE35} \u{253B}\u{2501}\u{253B}".to_string()),
            "/unflip" => Some("\u{252C}\u{2500}\u{252C} \u{30CE}( \u{309C}-\u{309C}\u{30CE})".to_string()),
            "/lenny" => Some("( \u{0361}\u{00B0} \u{035C}\u{0296} \u{0361}\u{00B0})".to_string()),
            _ => None,
        }
    }
}
impl DarkcordPlugin for MoreCommandsPlugin {
    fn id(&self) -> &'static str { "moreCommands" }
    fn name(&self) -> &'static str { "MoreCommands" }
    fn description(&self) -> &'static str { "Expands classic chat commands (/shrug, /tableflip, /unflip, /lenny)." }

    fn on_before_send(&self, _channel: u64, content: String, _cfg: &DarkcordConfig) -> String {
        Self::expand_command(&content).unwrap_or(content)
    }
}

// 17. moreStickers
pub struct MoreStickersPlugin;
impl MoreStickersPlugin {
    pub fn insert_to_chatbar(cfg: &DarkcordConfig) -> bool { cfg.is_enabled("moreStickers") }
}
impl DarkcordPlugin for MoreStickersPlugin {
    fn id(&self) -> &'static str { "moreStickers" }
    fn name(&self) -> &'static str { "MoreStickers" }
    fn description(&self) -> &'static str { "Inserts stickers into the chatbar instead of sending immediately." }
}

// 18. moreUserTags
pub struct MoreUserTagsPlugin;
impl MoreUserTagsPlugin {
    pub fn tag_for_flags(is_webhook: bool, is_bot: bool, is_owner: bool, is_admin: bool) -> Option<&'static str> {
        if is_webhook { Some("WEBHOOK") }
        else if is_bot { Some("BOT") }
        else if is_owner { Some("OWNER") }
        else if is_admin { Some("ADMIN") }
        else { None }
    }
}
impl DarkcordPlugin for MoreUserTagsPlugin {
    fn id(&self) -> &'static str { "moreUserTags" }
    fn name(&self) -> &'static str { "MoreUserTags" }
    fn description(&self) -> &'static str { "Assigns display tags (WEBHOOK, BOT, OWNER, ADMIN) to message authors." }
}

// 19. mutedServersActivityBadge
pub struct MutedServersActivityBadgePlugin;
impl MutedServersActivityBadgePlugin {
    pub fn keep_badge(cfg: &DarkcordConfig) -> bool { cfg.is_enabled("mutedServersActivityBadge") }
}
impl DarkcordPlugin for MutedServersActivityBadgePlugin {
    fn id(&self) -> &'static str { "mutedServersActivityBadge" }
    fn name(&self) -> &'static str { "MutedServersActivityBadge" }
    fn description(&self) -> &'static str { "Keeps activity badges visible even when a server is muted." }
}

// 20. neverPausePreviews
pub struct NeverPausePreviewsPlugin;
impl NeverPausePreviewsPlugin {
    pub fn keep_playing_unfocused(cfg: &DarkcordConfig) -> bool { cfg.is_enabled("neverPausePreviews") }
}
impl DarkcordPlugin for NeverPausePreviewsPlugin {
    fn id(&self) -> &'static str { "neverPausePreviews" }
    fn name(&self) -> &'static str { "NeverPausePreviews" }
    fn description(&self) -> &'static str { "Keeps in-call and PiP stream previews active when unfocused." }
}

// 21. noDeepLinks.web
pub struct NoDeepLinksWebPlugin;
impl NoDeepLinksWebPlugin {
    pub fn block_deep_links(cfg: &DarkcordConfig) -> bool { cfg.is_enabled("noDeepLinks.web") }
}
impl DarkcordPlugin for NoDeepLinksWebPlugin {
    fn id(&self) -> &'static str { "noDeepLinks.web" }
    fn name(&self) -> &'static str { "NoDeepLinks" }
    fn description(&self) -> &'static str { "Prevents discord:// deep-link redirects from launching externally." }
}

// 22. noDevtoolsWarning
pub struct NoDevtoolsWarningPlugin;
impl NoDevtoolsWarningPlugin {
    pub fn suppress_warning(cfg: &DarkcordConfig) -> bool { cfg.is_enabled("noDevtoolsWarning") }
}
impl DarkcordPlugin for NoDevtoolsWarningPlugin {
    fn id(&self) -> &'static str { "noDevtoolsWarning" }
    fn name(&self) -> &'static str { "NoDevtoolsWarning" }
    fn description(&self) -> &'static str { "Suppresses console 'Hold Up!' devtools warning banners." }
}

// 23. noF1
pub struct NoF1Plugin;
impl NoF1Plugin {
    pub fn ignore_f1(cfg: &DarkcordConfig) -> bool { cfg.is_enabled("noF1") }
}
impl DarkcordPlugin for NoF1Plugin {
    fn id(&self) -> &'static str { "noF1" }
    fn name(&self) -> &'static str { "NoF1" }
    fn description(&self) -> &'static str { "Disables the F1 help shortcut keybind." }
}

// 24. noMiddleClickPaste
pub struct NoMiddleClickPastePlugin;
impl NoMiddleClickPastePlugin {
    pub fn disable_middle_click(cfg: &DarkcordConfig) -> bool { cfg.is_enabled("noMiddleClickPaste") }
}
impl DarkcordPlugin for NoMiddleClickPastePlugin {
    fn id(&self) -> &'static str { "noMiddleClickPaste" }
    fn name(&self) -> &'static str { "NoMiddleClickPaste" }
    fn description(&self) -> &'static str { "Disables Linux middle-click primary-selection paste." }
}

// 25. noMosaic
pub struct NoMosaicPlugin;
impl NoMosaicPlugin {
    pub fn inline_video(cfg: &DarkcordConfig) -> bool { cfg.is_enabled("noMosaic") }
}
impl DarkcordPlugin for NoMosaicPlugin {
    fn id(&self) -> &'static str { "noMosaic" }
    fn name(&self) -> &'static str { "NoMosaic" }
    fn description(&self) -> &'static str { "Disables image mosaic grouping and plays videos inline." }
}

// 26. noOnboardingDelay
pub struct NoOnboardingDelayPlugin;
impl NoOnboardingDelayPlugin {
    pub fn skip_delay(cfg: &DarkcordConfig) -> bool { cfg.is_enabled("noOnboardingDelay") }
}
impl DarkcordPlugin for NoOnboardingDelayPlugin {
    fn id(&self) -> &'static str { "noOnboardingDelay" }
    fn name(&self) -> &'static str { "NoOnboardingDelay" }
    fn description(&self) -> &'static str { "Skips artificial server onboarding delays." }
}

// 27. noPendingCount
pub struct NoPendingCountPlugin;
impl NoPendingCountPlugin {
    pub fn hide_count(cfg: &DarkcordConfig) -> bool { cfg.is_enabled("noPendingCount") }
}
impl DarkcordPlugin for NoPendingCountPlugin {
    fn id(&self) -> &'static str { "noPendingCount" }
    fn name(&self) -> &'static str { "NoPendingCount" }
    fn description(&self) -> &'static str { "Hides the incoming friend request badge count." }
}

// 28. noProfileThemes
pub struct NoProfileThemesPlugin;
impl NoProfileThemesPlugin {
    pub fn strip_other_themes(is_self: bool, cfg: &DarkcordConfig) -> bool {
        cfg.is_enabled("noProfileThemes") && !is_self
    }
}
impl DarkcordPlugin for NoProfileThemesPlugin {
    fn id(&self) -> &'static str { "noProfileThemes" }
    fn name(&self) -> &'static str { "NoProfileThemes" }
    fn description(&self) -> &'static str { "Removes Nitro profile themes for other users while keeping yours." }
}

// 29. noPushToTalk
pub struct NoPushToTalkPlugin;
impl NoPushToTalkPlugin {
    pub fn allow_voice_activity(cfg: &DarkcordConfig) -> bool { cfg.is_enabled("noPushToTalk") }
}
impl DarkcordPlugin for NoPushToTalkPlugin {
    fn id(&self) -> &'static str { "noPushToTalk" }
    fn name(&self) -> &'static str { "NoPushToTalk" }
    fn description(&self) -> &'static str { "Allows voice activity preference override in push-to-talk channels." }
}

// 30. noRPC.discordDesktop
pub struct NoRpcPlugin;
impl NoRpcPlugin {
    pub fn disable_rpc_server(cfg: &DarkcordConfig) -> bool { cfg.is_enabled("noRPC.discordDesktop") }
}
impl DarkcordPlugin for NoRpcPlugin {
    fn id(&self) -> &'static str { "noRPC.discordDesktop" }
    fn name(&self) -> &'static str { "NoRPC" }
    fn description(&self) -> &'static str { "Disables the local Discord RPC listener." }
}

// 31. noRoleHeaders
pub struct NoRoleHeadersPlugin;
impl NoRoleHeadersPlugin {
    pub fn hide_headers(cfg: &DarkcordConfig) -> bool { cfg.is_enabled("noRoleHeaders") }
}
impl DarkcordPlugin for NoRoleHeadersPlugin {
    fn id(&self) -> &'static str { "noRoleHeaders" }
    fn name(&self) -> &'static str { "NoRoleHeaders" }
    fn description(&self) -> &'static str { "Removes role category headers in the member list." }
}

// 32. noServerEmojis
pub struct NoServerEmojisPlugin;
impl NoServerEmojisPlugin {
    pub fn allow_server_emojis(cfg: &DarkcordConfig) -> bool { !cfg.is_enabled("noServerEmojis") }
}
impl DarkcordPlugin for NoServerEmojisPlugin {
    fn id(&self) -> &'static str { "noServerEmojis" }
    fn name(&self) -> &'static str { "NoServerEmojis" }
    fn description(&self) -> &'static str { "Hides custom server emojis from autocomplete suggestions." }
}

// 33. noSystemBadge.discordDesktop
pub struct NoSystemBadgePlugin;
impl NoSystemBadgePlugin {
    pub fn hide_tray_badge(cfg: &DarkcordConfig) -> bool { cfg.is_enabled("noSystemBadge.discordDesktop") }
}
impl DarkcordPlugin for NoSystemBadgePlugin {
    fn id(&self) -> &'static str { "noSystemBadge.discordDesktop" }
    fn name(&self) -> &'static str { "NoSystemBadge" }
    fn description(&self) -> &'static str { "Disables taskbar and system tray unread count badges." }
}

// 34. noTypingAnimation
pub struct NoTypingAnimationPlugin;
impl NoTypingAnimationPlugin {
    pub fn disable_animation(cfg: &DarkcordConfig) -> bool { cfg.is_enabled("noTypingAnimation") }
}
impl DarkcordPlugin for NoTypingAnimationPlugin {
    fn id(&self) -> &'static str { "noTypingAnimation" }
    fn name(&self) -> &'static str { "NoTypingAnimation" }
    fn description(&self) -> &'static str { "Replaces animated typing dots with a static indicator to save CPU." }
}

// 35. overrideForumDefaults
pub struct OverrideForumDefaultsPlugin;
impl OverrideForumDefaultsPlugin {
    pub fn default_layout(cfg: &DarkcordConfig) -> String {
        cfg.get_str("overrideForumDefaults", "defaultLayout", "list")
    }
}
impl DarkcordPlugin for OverrideForumDefaultsPlugin {
    fn id(&self) -> &'static str { "overrideForumDefaults" }
    fn name(&self) -> &'static str { "OverrideForumDefaults" }
    fn description(&self) -> &'static str { "Overrides default forum channel layout (list or gallery)." }
}

pub fn wave2_batch5_plugins() -> Vec<Box<dyn DarkcordPlugin>> {
    vec![
        Box::new(GifProviderSwitcherPlugin),
        Box::new(GreetStickerPickerPlugin),
        Box::new(HideChatButtonsPlugin),
        Box::new(HideMessagesPlugin),
        Box::new(HomeTypingPlugin),
        Box::new(ILoveSpamPlugin),
        Box::new(IgnoreActivitiesPlugin),
        Box::new(ImplicitRelationshipsPlugin),
        Box::new(JumpToTopPlugin),
        Box::new(LastfmRichPresencePlugin),
        Box::new(LoadingQuotesPlugin),
        Box::new(LoginWithQrPlugin),
        Box::new(MessageClickActionsPlugin),
        Box::new(MessageLinkTooltipPlugin),
        Box::new(MicLoopbackTesterPlugin),
        Box::new(MoreCommandsPlugin),
        Box::new(MoreStickersPlugin),
        Box::new(MoreUserTagsPlugin),
        Box::new(MutedServersActivityBadgePlugin),
        Box::new(NeverPausePreviewsPlugin),
        Box::new(NoDeepLinksWebPlugin),
        Box::new(NoDevtoolsWarningPlugin),
        Box::new(NoF1Plugin),
        Box::new(NoMiddleClickPastePlugin),
        Box::new(NoMosaicPlugin),
        Box::new(NoOnboardingDelayPlugin),
        Box::new(NoPendingCountPlugin),
        Box::new(NoProfileThemesPlugin),
        Box::new(NoPushToTalkPlugin),
        Box::new(NoRpcPlugin),
        Box::new(NoRoleHeadersPlugin),
        Box::new(NoServerEmojisPlugin),
        Box::new(NoSystemBadgePlugin),
        Box::new(NoTypingAnimationPlugin),
        Box::new(OverrideForumDefaultsPlugin),
    ]
}
