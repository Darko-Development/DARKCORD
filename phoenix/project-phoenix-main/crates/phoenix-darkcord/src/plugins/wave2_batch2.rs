//! Wave-2 Batch 2: 35 real Rust implementations promoted from `wave2.rs`
//! descriptor stubs into functional `DarkcordPlugin` implementations.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use parking_lot::Mutex;
use regex::Regex;

use crate::{DarkcordConfig, DarkcordPlugin, PluginNotification, log};

// ---------------------------------------------------------------------------
// 1. sedEnhanced
// ---------------------------------------------------------------------------
pub struct SedEnhancedPlugin;

impl SedEnhancedPlugin {
    /// Applies a `s/find/replace/[g]` expression to `target`.
    pub fn apply_sed(expr: &str, target: &str) -> Option<String> {
        let rest = expr.strip_prefix("s/")?;
        let mut parts = rest.splitn(3, '/');
        let find = parts.next()?;
        let repl = parts.next()?;
        let flags = parts.next().unwrap_or("");
        if find.is_empty() {
            return None;
        }
        if flags.contains('g') {
            Some(target.replace(find, repl))
        } else {
            Some(target.replacen(find, repl, 1))
        }
    }
}

impl DarkcordPlugin for SedEnhancedPlugin {
    fn id(&self) -> &'static str { "sedEnhanced" }
    fn name(&self) -> &'static str { "SedEnhanced" }
    fn description(&self) -> &'static str { "Applies s/find/replace/g text substitutions to messages." }
}

// ---------------------------------------------------------------------------
// 2. messageLatency
// ---------------------------------------------------------------------------
pub struct MessageLatencyPlugin;

impl MessageLatencyPlugin {
    pub fn is_slow(send_ms: u64, ack_ms: u64, cfg: &DarkcordConfig) -> Option<u64> {
        let threshold_secs = cfg
            .get_value("messageLatency", "latency")
            .and_then(|v| v.as_f64())
            .unwrap_or(2.0);
        let diff_ms = ack_ms.saturating_sub(send_ms);
        if (diff_ms as f64) >= threshold_secs * 1000.0 {
            Some(diff_ms)
        } else {
            None
        }
    }
}

impl DarkcordPlugin for MessageLatencyPlugin {
    fn id(&self) -> &'static str { "messageLatency" }
    fn name(&self) -> &'static str { "MessageLatency" }
    fn description(&self) -> &'static str { "Flags messages that took longer than the configured threshold to send." }
}

// ---------------------------------------------------------------------------
// 3. messageFetchTimer
// ---------------------------------------------------------------------------
pub struct MessageFetchTimerPlugin;

impl MessageFetchTimerPlugin {
    pub fn format_elapsed(ms: u64) -> String {
        if ms >= 1000 {
            format!("{:.2}s", ms as f64 / 1000.0)
        } else {
            format!("{ms}ms")
        }
    }
}

impl DarkcordPlugin for MessageFetchTimerPlugin {
    fn id(&self) -> &'static str { "messageFetchTimer" }
    fn name(&self) -> &'static str { "MessageFetchTimer" }
    fn description(&self) -> &'static str { "Formats channel message fetch timings in ms or seconds." }
}

// ---------------------------------------------------------------------------
// 4. messageBurst
// ---------------------------------------------------------------------------
pub struct MessageBurstPlugin;

impl MessageBurstPlugin {
    pub fn is_same_burst(prev_secs: u64, next_secs: u64, cfg: &DarkcordConfig) -> bool {
        let window = cfg
            .get_value("messageBurst", "burstDuration")
            .and_then(|v| v.as_u64())
            .unwrap_or(300);
        next_secs.saturating_sub(prev_secs) <= window
    }
}

impl DarkcordPlugin for MessageBurstPlugin {
    fn id(&self) -> &'static str { "messageBurst" }
    fn name(&self) -> &'static str { "MessageBurst" }
    fn description(&self) -> &'static str { "Groups consecutive messages sent within the configured burst duration." }
}

// ---------------------------------------------------------------------------
// 5. onePingPerDM
// ---------------------------------------------------------------------------
pub struct OnePingPerDmPlugin;

static PINGED_DMS: LazyLock<Mutex<HashSet<u64>>> = LazyLock::new(|| Mutex::new(HashSet::new()));

impl OnePingPerDmPlugin {
    pub fn should_notify(channel_id: u64) -> bool {
        PINGED_DMS.lock().insert(channel_id)
    }

    pub fn mark_read(channel_id: u64) {
        PINGED_DMS.lock().remove(&channel_id);
    }
}

impl DarkcordPlugin for OnePingPerDmPlugin {
    fn id(&self) -> &'static str { "onePingPerDM" }
    fn name(&self) -> &'static str { "OnePingPerDM" }
    fn description(&self) -> &'static str { "Limits DM notifications to one ping per conversation until read." }
}

// ---------------------------------------------------------------------------
// 6. replyPingControl
// ---------------------------------------------------------------------------
pub struct ReplyPingControlPlugin;

impl ReplyPingControlPlugin {
    pub fn should_ping_for_reply(is_reply_to_me: bool, cfg: &DarkcordConfig) -> bool {
        if !is_reply_to_me {
            return false;
        }
        cfg.get_bool("replyPingControl", "alwaysPingOnReply", true)
    }
}

impl DarkcordPlugin for ReplyPingControlPlugin {
    fn id(&self) -> &'static str { "replyPingControl" }
    fn name(&self) -> &'static str { "ReplyPingControl" }
    fn description(&self) -> &'static str { "Controls whether replies to your messages always trigger pings." }
}

// ---------------------------------------------------------------------------
// 7. quickReply
// ---------------------------------------------------------------------------
pub struct QuickReplyPlugin;

impl QuickReplyPlugin {
    pub fn should_mention_default(cfg: &DarkcordConfig) -> bool {
        cfg.get_bool("quickReply", "shouldMention", true)
    }
}

impl DarkcordPlugin for QuickReplyPlugin {
    fn id(&self) -> &'static str { "quickReply" }
    fn name(&self) -> &'static str { "QuickReply" }
    fn description(&self) -> &'static str { "Configures default mention-on-reply behavior for quick replies." }
}

// ---------------------------------------------------------------------------
// 8. showMeYourName
// ---------------------------------------------------------------------------
pub struct ShowMeYourNamePlugin;

impl ShowMeYourNamePlugin {
    pub fn format_name(nick: &str, username: &str, cfg: &DarkcordConfig) -> String {
        let mode = cfg.get_str("showMeYourName", "mode", "user-nick");
        if nick.is_empty() || nick == username {
            return username.to_string();
        }
        match mode.as_str() {
            "nick-user" => format!("{nick} (@{username})"),
            "user" => username.to_string(),
            _ => format!("{username} ({nick})"),
        }
    }
}

impl DarkcordPlugin for ShowMeYourNamePlugin {
    fn id(&self) -> &'static str { "showMeYourName" }
    fn name(&self) -> &'static str { "ShowMeYourName" }
    fn description(&self) -> &'static str { "Displays usernames alongside server nicknames in messages." }
}

// ---------------------------------------------------------------------------
// 9. userMessagesPronouns
// ---------------------------------------------------------------------------
pub struct UserMessagesPronounsPlugin;

static PRONOUNS: LazyLock<Mutex<HashMap<u64, String>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

impl UserMessagesPronounsPlugin {
    pub fn set_pronouns(user_id: u64, pronouns: impl Into<String>) {
        PRONOUNS.lock().insert(user_id, pronouns.into());
    }

    pub fn get_pronouns(user_id: u64) -> Option<String> {
        PRONOUNS.lock().get(&user_id).cloned()
    }
}

impl DarkcordPlugin for UserMessagesPronounsPlugin {
    fn id(&self) -> &'static str { "userMessagesPronouns" }
    fn name(&self) -> &'static str { "UserMessagesPronouns" }
    fn description(&self) -> &'static str { "Stores and displays user pronouns next to chat messages." }
}

// ---------------------------------------------------------------------------
// 10. streaks
// ---------------------------------------------------------------------------
pub struct StreaksPlugin;

static STREAKS: LazyLock<Mutex<HashMap<u64, (u64, u32)>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

impl StreaksPlugin {
    pub fn reset_user(user_id: u64) {
        STREAKS.lock().remove(&user_id);
    }

    /// Records a DM on `day_index` (unix_secs / 86400) and returns updated streak.
    pub fn record_dm(user_id: u64, day_index: u64) -> u32 {
        let mut map = STREAKS.lock();
        let entry = map.entry(user_id).or_insert((day_index, 1));
        if day_index == entry.0 {
            return entry.1;
        }
        if day_index == entry.0 + 1 {
            entry.1 = entry.1.saturating_add(1);
        } else if day_index > entry.0 + 1 {
            entry.1 = 1;
        }
        entry.0 = day_index;
        entry.1
    }
}

impl DarkcordPlugin for StreaksPlugin {
    fn id(&self) -> &'static str { "streaks" }
    fn name(&self) -> &'static str { "Streaks" }
    fn description(&self) -> &'static str { "Tracks consecutive daily DM streaks per user." }
}

// ---------------------------------------------------------------------------
// 11. voiceStats
// ---------------------------------------------------------------------------
pub struct VoiceStatsPlugin;

static VOICE_TOTALS: LazyLock<Mutex<HashMap<u64, u64>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

impl VoiceStatsPlugin {
    pub fn add_seconds(channel_id: u64, secs: u64) -> u64 {
        let mut map = VOICE_TOTALS.lock();
        let total = map.entry(channel_id).or_insert(0);
        *total = total.saturating_add(secs);
        *total
    }

    pub fn format_duration(secs: u64) -> String {
        let h = secs / 3600;
        let m = (secs % 3600) / 60;
        let s = secs % 60;
        if h > 0 {
            format!("{h}h {m}m {s}s")
        } else if m > 0 {
            format!("{m}m {s}s")
        } else {
            format!("{s}s")
        }
    }
}

impl DarkcordPlugin for VoiceStatsPlugin {
    fn id(&self) -> &'static str { "voiceStats" }
    fn name(&self) -> &'static str { "VoiceStats" }
    fn description(&self) -> &'static str { "Tracks cumulative time spent in voice channels." }
}

// ---------------------------------------------------------------------------
// 12. voiceChannelLog
// ---------------------------------------------------------------------------
pub struct VoiceChannelLogPlugin;

impl VoiceChannelLogPlugin {
    pub fn log_event(channel_id: u64, user_id: u64, event: &str) {
        log::plugin(
            "voiceChannelLog",
            format!("ch={channel_id} user={user_id} event={event}"),
        );
    }
}

impl DarkcordPlugin for VoiceChannelLogPlugin {
    fn id(&self) -> &'static str { "voiceChannelLog" }
    fn name(&self) -> &'static str { "VoiceChannelLog" }
    fn description(&self) -> &'static str { "Logs voice channel joins, leaves, mutes, cameras, and streams." }
}

// ---------------------------------------------------------------------------
// 13. sendTrail
// ---------------------------------------------------------------------------
pub struct SendTrailPlugin;

static SEND_TRAIL: LazyLock<Mutex<Vec<(u64, u64, String)>>> = LazyLock::new(|| Mutex::new(Vec::new()));

impl SendTrailPlugin {
    pub fn record(channel_id: u64, msg_id: u64, preview: String) {
        let mut guard = SEND_TRAIL.lock();
        guard.push((channel_id, msg_id, preview));
        if guard.len() > 500 {
            let drop_n = guard.len() - 500;
            guard.drain(0..drop_n);
        }
    }

    pub fn snapshot() -> Vec<(u64, u64, String)> {
        SEND_TRAIL.lock().clone()
    }
}

impl DarkcordPlugin for SendTrailPlugin {
    fn id(&self) -> &'static str { "sendTrail" }
    fn name(&self) -> &'static str { "SendTrail" }
    fn description(&self) -> &'static str { "Tracks newly sent messages in a local history list." }
}

// ---------------------------------------------------------------------------
// 14. iRememberYou
// ---------------------------------------------------------------------------
pub struct IRememberYouPlugin;

static REMEMBERED: LazyLock<Mutex<HashMap<u64, String>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

impl IRememberYouPlugin {
    pub fn remember(user_id: u64, tag: impl Into<String>) {
        REMEMBERED.lock().insert(user_id, tag.into());
    }

    pub fn recall(user_id: u64) -> Option<String> {
        REMEMBERED.lock().get(&user_id).cloned()
    }
}

impl DarkcordPlugin for IRememberYouPlugin {
    fn id(&self) -> &'static str { "iRememberYou" }
    fn name(&self) -> &'static str { "IRememberYou" }
    fn description(&self) -> &'static str { "Locally remembers users you have previously encountered." }
}

// ---------------------------------------------------------------------------
// 15. pinDms
// ---------------------------------------------------------------------------
pub struct PinDmsPlugin;

static PINNED_DMS: LazyLock<Mutex<Vec<u64>>> = LazyLock::new(|| Mutex::new(Vec::new()));

impl PinDmsPlugin {
    pub fn pin(channel_id: u64) {
        let mut list = PINNED_DMS.lock();
        if !list.contains(&channel_id) {
            list.push(channel_id);
        }
    }

    pub fn unpin(channel_id: u64) {
        PINNED_DMS.lock().retain(|&id| id != channel_id);
    }

    pub fn list() -> Vec<u64> {
        PINNED_DMS.lock().clone()
    }
}

impl DarkcordPlugin for PinDmsPlugin {
    fn id(&self) -> &'static str { "pinDms" }
    fn name(&self) -> &'static str { "PinDMs" }
    fn description(&self) -> &'static str { "Manages pinned DM channels and their display order." }
}

// ---------------------------------------------------------------------------
// 16. pluginStars
// ---------------------------------------------------------------------------
pub struct PluginStarsPlugin;

static STARRED: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(|| Mutex::new(HashSet::new()));

impl PluginStarsPlugin {
    pub fn toggle(plugin_id: &str) -> bool {
        let mut set = STARRED.lock();
        if set.contains(plugin_id) {
            set.remove(plugin_id);
            false
        } else {
            set.insert(plugin_id.to_string());
            true
        }
    }

    pub fn is_starred(plugin_id: &str) -> bool {
        STARRED.lock().contains(plugin_id)
    }
}

impl DarkcordPlugin for PluginStarsPlugin {
    fn id(&self) -> &'static str { "pluginStars" }
    fn name(&self) -> &'static str { "PluginStars" }
    fn description(&self) -> &'static str { "Stars favourite plugins to pin them to the top of the list." }
}

// ---------------------------------------------------------------------------
// 17. betterFolders
// ---------------------------------------------------------------------------
pub struct BetterFoldersPlugin;

impl BetterFoldersPlugin {
    pub fn sidebar_enabled(cfg: &DarkcordConfig) -> bool {
        cfg.get_bool("betterFolders", "sidebar", true)
    }
}

impl DarkcordPlugin for BetterFoldersPlugin {
    fn id(&self) -> &'static str { "betterFolders" }
    fn name(&self) -> &'static str { "BetterFolders" }
    fn description(&self) -> &'static str { "Configures dedicated folder sidebar display behavior." }
}

// ---------------------------------------------------------------------------
// 18. inviteDefaults
// ---------------------------------------------------------------------------
pub struct InviteDefaultsPlugin;

impl InviteDefaultsPlugin {
    pub fn max_age_secs(cfg: &DarkcordConfig) -> u64 {
        cfg.get_value("inviteDefaults", "inviteDuration")
            .and_then(|v| v.as_u64())
            .unwrap_or(604_800) // 7 days default
    }

    pub fn max_uses(cfg: &DarkcordConfig) -> u64 {
        cfg.get_value("inviteDefaults", "maxUses")
            .and_then(|v| v.as_u64())
            .unwrap_or(0)
    }
}

impl DarkcordPlugin for InviteDefaultsPlugin {
    fn id(&self) -> &'static str { "inviteDefaults" }
    fn name(&self) -> &'static str { "InviteDefaults" }
    fn description(&self) -> &'static str { "Provides default invite expiration duration and max-use counts." }
}

// ---------------------------------------------------------------------------
// 19. notificationTitle.discordDesktop
// ---------------------------------------------------------------------------
pub struct NotificationTitlePlugin;

impl NotificationTitlePlugin {
    pub fn format_title(author: &str, channel: &str, guild: Option<&str>) -> String {
        match guild {
            Some(g) if !g.is_empty() => format!("{author} (#{channel} • {g})"),
            _ => format!("{author} ({channel})"),
        }
    }
}

impl DarkcordPlugin for NotificationTitlePlugin {
    fn id(&self) -> &'static str { "notificationTitle.discordDesktop" }
    fn name(&self) -> &'static str { "NotificationTitle" }
    fn description(&self) -> &'static str { "Formats desktop notifications with author, channel, and server context." }
}

// ---------------------------------------------------------------------------
// 20. notificationVolume
// ---------------------------------------------------------------------------
pub struct NotificationVolumePlugin;

impl NotificationVolumePlugin {
    pub fn volume_scalar(cfg: &DarkcordConfig) -> f32 {
        cfg.get_value("notificationVolume", "notificationVolume")
            .and_then(|v| v.as_f64())
            .map(|n| (n as f32 / 100.0).clamp(0.0, 1.0))
            .unwrap_or(1.0)
    }
}

impl DarkcordPlugin for NotificationVolumePlugin {
    fn id(&self) -> &'static str { "notificationVolume" }
    fn name(&self) -> &'static str { "NotificationVolume" }
    fn description(&self) -> &'static str { "Scales notification sound volume between 0% and 100%." }
}

// ---------------------------------------------------------------------------
// 21. fixSpotifyEmbeds.desktop
// ---------------------------------------------------------------------------
pub struct FixSpotifyEmbedsPlugin;

impl FixSpotifyEmbedsPlugin {
    pub fn volume_percent(cfg: &DarkcordConfig) -> u32 {
        cfg.get_value("fixSpotifyEmbeds.desktop", "volume")
            .and_then(|v| v.as_u64())
            .map(|n| (n as u32).clamp(0, 100))
            .unwrap_or(10)
    }
}

impl DarkcordPlugin for FixSpotifyEmbedsPlugin {
    fn id(&self) -> &'static str { "fixSpotifyEmbeds.desktop" }
    fn name(&self) -> &'static str { "FixSpotifyEmbeds" }
    fn description(&self) -> &'static str { "Caps Spotify embed volume to a comfortable default (10%)." }
}

// ---------------------------------------------------------------------------
// 22. moyai
// ---------------------------------------------------------------------------
pub struct MoyaiPlugin;

impl MoyaiPlugin {
    pub fn volume(cfg: &DarkcordConfig) -> f32 {
        cfg.get_value("moyai", "volume")
            .and_then(|v| v.as_f64())
            .map(|n| (n as f32).clamp(0.0, 1.0))
            .unwrap_or(0.5)
    }
}

impl DarkcordPlugin for MoyaiPlugin {
    fn id(&self) -> &'static str { "moyai" }
    fn name(&self) -> &'static str { "Moyai" }
    fn description(&self) -> &'static str { "Plays the vine boom volume profile on configured triggers." }

    fn on_message_received(
        &self,
        _channel: u64,
        _author: u64,
        content: &str,
        _cfg: &DarkcordConfig,
    ) -> Option<PluginNotification> {
        if content.contains('\u{1F5FF}') {
            return Some(PluginNotification {
                plugin: "moyai",
                title: "Moyai trigger".to_string(),
                body: "Detected moyai emoji in incoming message.".to_string(),
            });
        }
        None
    }
}

// ---------------------------------------------------------------------------
// 23. soggy
// ---------------------------------------------------------------------------
pub struct SoggyPlugin;

impl SoggyPlugin {
    pub fn volume(cfg: &DarkcordConfig) -> f32 {
        cfg.get_value("soggy", "volume")
            .and_then(|v| v.as_f64())
            .map(|n| (n as f32).clamp(0.0, 1.0))
            .unwrap_or(0.0)
    }
}

impl DarkcordPlugin for SoggyPlugin {
    fn id(&self) -> &'static str { "soggy" }
    fn name(&self) -> &'static str { "Soggy" }
    fn description(&self) -> &'static str { "Controls optional song playback volume (0 to disable)." }
}

// ---------------------------------------------------------------------------
// 24. toastNotifications
// ---------------------------------------------------------------------------
pub struct ToastNotificationsPlugin;

impl ToastNotificationsPlugin {
    pub fn position(cfg: &DarkcordConfig) -> String {
        let pos = cfg.get_str("toastNotifications", "position", "bottom-left");
        match pos.as_str() {
            "top-left" | "top-right" | "bottom-left" | "bottom-right" => pos,
            _ => "bottom-left".to_string(),
        }
    }
}

impl DarkcordPlugin for ToastNotificationsPlugin {
    fn id(&self) -> &'static str { "toastNotifications" }
    fn name(&self) -> &'static str { "ToastNotifications" }
    fn description(&self) -> &'static str { "Configures screen corner placement for toast notifications." }
}

// ---------------------------------------------------------------------------
// 25. ircColors
// ---------------------------------------------------------------------------
pub struct IrcColorsPlugin;

impl IrcColorsPlugin {
    /// Deterministically maps a user ID to an HSL hue (0..360) and clamped lightness.
    pub fn hsl_for_user(user_id: u64, cfg: &DarkcordConfig) -> (u16, u8, u8) {
        let mut h = user_id;
        h ^= h >> 30;
        h = h.wrapping_mul(0xbf58_476d_1ce4_e5b9);
        h ^= h >> 27;
        let hue = (h % 360) as u16;
        let lightness = cfg
            .get_value("ircColors", "lightness")
            .and_then(|v| v.as_u64())
            .map(|n| (n as u8).clamp(20, 90))
            .unwrap_or(70);
        (hue, 75, lightness)
    }
}

impl DarkcordPlugin for IrcColorsPlugin {
    fn id(&self) -> &'static str { "ircColors" }
    fn name(&self) -> &'static str { "IrcColors" }
    fn description(&self) -> &'static str { "Assigns deterministic readable HSL colors to usernames." }
}

// ---------------------------------------------------------------------------
// 26. copyUserMention
// ---------------------------------------------------------------------------
pub struct CopyUserMentionPlugin;

impl CopyUserMentionPlugin {
    pub fn format_mention(user_id: u64) -> String {
        format!("<@{user_id}>")
    }
}

impl DarkcordPlugin for CopyUserMentionPlugin {
    fn id(&self) -> &'static str { "copyUserMention" }
    fn name(&self) -> &'static str { "CopyUserMention" }
    fn description(&self) -> &'static str { "Formats a Discord <@user_id> mention string for copying." }
}

// ---------------------------------------------------------------------------
// 27. copyUserURLs
// ---------------------------------------------------------------------------
pub struct CopyUserUrlsPlugin;

impl CopyUserUrlsPlugin {
    pub fn profile_url(user_id: u64) -> String {
        format!("https://discord.com/users/{user_id}")
    }
}

impl DarkcordPlugin for CopyUserUrlsPlugin {
    fn id(&self) -> &'static str { "copyUserURLs" }
    fn name(&self) -> &'static str { "CopyUserURLs" }
    fn description(&self) -> &'static str { "Builds canonical Discord user profile URLs for copying." }
}

// ---------------------------------------------------------------------------
// 28. copyStatusUrls
// ---------------------------------------------------------------------------
pub struct CopyStatusUrlsPlugin;

impl CopyStatusUrlsPlugin {
    pub fn extract_url(status_text: &str) -> Option<String> {
        static RE_URL: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"https?://[^\s<>]+").unwrap());
        RE_URL.find(status_text).map(|m| m.as_str().to_string())
    }
}

impl DarkcordPlugin for CopyStatusUrlsPlugin {
    fn id(&self) -> &'static str { "copyStatusUrls" }
    fn name(&self) -> &'static str { "CopyStatusUrls" }
    fn description(&self) -> &'static str { "Extracts clickable URLs from a user's custom status text." }
}

// ---------------------------------------------------------------------------
// 29. copyProfileColors
// ---------------------------------------------------------------------------
pub struct CopyProfileColorsPlugin;

impl CopyProfileColorsPlugin {
    pub fn format_hex(rgb_u32: u32) -> String {
        format!("#{:06x}", rgb_u32 & 0xFF_FFFF)
    }
}

impl DarkcordPlugin for CopyProfileColorsPlugin {
    fn id(&self) -> &'static str { "copyProfileColors" }
    fn name(&self) -> &'static str { "CopyProfileColors" }
    fn description(&self) -> &'static str { "Formats user profile theme colors as lowercase hex strings." }
}

// ---------------------------------------------------------------------------
// 30. viewRaw
// ---------------------------------------------------------------------------
pub struct ViewRawPlugin;

impl ViewRawPlugin {
    pub fn format_message_json(channel_id: u64, msg_id: u64, author_id: u64, content: &str) -> String {
        serde_json::json!({
            "channel_id": channel_id.to_string(),
            "id": msg_id.to_string(),
            "author_id": author_id.to_string(),
            "content": content,
        })
        .to_string()
    }
}

impl DarkcordPlugin for ViewRawPlugin {
    fn id(&self) -> &'static str { "viewRaw" }
    fn name(&self) -> &'static str { "ViewRaw" }
    fn description(&self) -> &'static str { "Exports raw JSON representation of a message for inspection." }
}

// ---------------------------------------------------------------------------
// 31. viewRawVariant
// ---------------------------------------------------------------------------
pub struct ViewRawVariantPlugin;

impl ViewRawVariantPlugin {
    pub fn format_entity(kind: &str, id: u64, label: &str) -> String {
        serde_json::json!({
            "type": kind,
            "id": id.to_string(),
            "label": label,
        })
        .to_string()
    }
}

impl DarkcordPlugin for ViewRawVariantPlugin {
    fn id(&self) -> &'static str { "viewRawVariant" }
    fn name(&self) -> &'static str { "ViewRawVariant" }
    fn description(&self) -> &'static str { "Formats raw JSON metadata for messages, channels, or guilds." }
}

// ---------------------------------------------------------------------------
// 32. universalMention
// ---------------------------------------------------------------------------
pub struct UniversalMentionPlugin;

impl UniversalMentionPlugin {
    pub fn format_mention(user_id: u64) -> String {
        format!("<@{user_id}>")
    }
}

impl DarkcordPlugin for UniversalMentionPlugin {
    fn id(&self) -> &'static str { "universalMention" }
    fn name(&self) -> &'static str { "UniversalMention" }
    fn description(&self) -> &'static str { "Formats user mentions consistently across servers." }
}

// ---------------------------------------------------------------------------
// 33. platformSpoofer
// ---------------------------------------------------------------------------
pub struct PlatformSpooferPlugin;

impl PlatformSpooferPlugin {
    pub fn target_platform(cfg: &DarkcordConfig) -> &'static str {
        match cfg.get_str("platformSpoofer", "platform", "desktop").as_str() {
            "web" => "Discord Web",
            "android" => "Discord Android",
            "ios" => "Discord iOS",
            "embedded" => "Discord Embedded",
            _ => "Discord Client",
        }
    }
}

impl DarkcordPlugin for PlatformSpooferPlugin {
    fn id(&self) -> &'static str { "platformSpoofer" }
    fn name(&self) -> &'static str { "PlatformSpoofer" }
    fn description(&self) -> &'static str { "Selects the reported client platform string (desktop, web, mobile)." }
}

// ---------------------------------------------------------------------------
// 34. platformIndicators
// ---------------------------------------------------------------------------
pub struct PlatformIndicatorsPlugin;

impl PlatformIndicatorsPlugin {
    pub fn describe_clients(desktop: bool, mobile: bool, web: bool, embedded: bool) -> Vec<&'static str> {
        let mut out = Vec::new();
        if desktop { out.push("Desktop"); }
        if mobile { out.push("Mobile"); }
        if web { out.push("Web"); }
        if embedded { out.push("Embedded"); }
        out
    }
}

impl DarkcordPlugin for PlatformIndicatorsPlugin {
    fn id(&self) -> &'static str { "platformIndicators" }
    fn name(&self) -> &'static str { "PlatformIndicators" }
    fn description(&self) -> &'static str { "Summarizes active client platforms (Desktop, Mobile, Web, Embedded)." }
}

// ---------------------------------------------------------------------------
// 35. blurNsfw
// ---------------------------------------------------------------------------
pub struct BlurNsfwPlugin;

impl BlurNsfwPlugin {
    pub fn blur_pixels(cfg: &DarkcordConfig) -> f32 {
        cfg.get_value("blurNsfw", "blurAmount")
            .and_then(|v| v.as_f64())
            .map(|n| (n as f32).clamp(0.0, 50.0))
            .unwrap_or(10.0)
    }
}

impl DarkcordPlugin for BlurNsfwPlugin {
    fn id(&self) -> &'static str { "blurNsfw" }
    fn name(&self) -> &'static str { "BlurNsfw" }
    fn description(&self) -> &'static str { "Configures blur radius in pixels for NSFW-flagged attachments." }
}

pub fn wave2_batch2_plugins() -> Vec<Box<dyn DarkcordPlugin>> {
    vec![
        Box::new(SedEnhancedPlugin),
        Box::new(MessageLatencyPlugin),
        Box::new(MessageFetchTimerPlugin),
        Box::new(MessageBurstPlugin),
        Box::new(OnePingPerDmPlugin),
        Box::new(ReplyPingControlPlugin),
        Box::new(QuickReplyPlugin),
        Box::new(ShowMeYourNamePlugin),
        Box::new(UserMessagesPronounsPlugin),
        Box::new(StreaksPlugin),
        Box::new(VoiceStatsPlugin),
        Box::new(VoiceChannelLogPlugin),
        Box::new(SendTrailPlugin),
        Box::new(IRememberYouPlugin),
        Box::new(PinDmsPlugin),
        Box::new(PluginStarsPlugin),
        Box::new(BetterFoldersPlugin),
        Box::new(InviteDefaultsPlugin),
        Box::new(NotificationTitlePlugin),
        Box::new(NotificationVolumePlugin),
        Box::new(FixSpotifyEmbedsPlugin),
        Box::new(MoyaiPlugin),
        Box::new(SoggyPlugin),
        Box::new(ToastNotificationsPlugin),
        Box::new(IrcColorsPlugin),
        Box::new(CopyUserMentionPlugin),
        Box::new(CopyUserUrlsPlugin),
        Box::new(CopyStatusUrlsPlugin),
        Box::new(CopyProfileColorsPlugin),
        Box::new(ViewRawPlugin),
        Box::new(ViewRawVariantPlugin),
        Box::new(UniversalMentionPlugin),
        Box::new(PlatformSpooferPlugin),
        Box::new(PlatformIndicatorsPlugin),
        Box::new(BlurNsfwPlugin),
    ]
}
