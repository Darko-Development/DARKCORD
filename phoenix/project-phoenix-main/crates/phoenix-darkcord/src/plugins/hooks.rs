//! Final 12 Tier-1 `src/darkcordplugins/` ports + Wave 1 (28 plugins) of
//! Phoenix/GPUI Hook plugins (`messageLoggerEnhanced`, `VolumeBooster`,
//! `audioLimiter`, `callTimer`, `ClientDiagnostics`, `Surveillance`, etc.).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use std::time::{SystemTime, UNIX_EPOCH};

use parking_lot::Mutex;
use serde_json::Value;

use crate::config::DarkcordConfig;
use crate::{DarkcordPlugin, PluginNotification};

#[derive(Debug, Clone)]
pub struct EditHistoryEntry {
    pub channel_id: u64,
    pub message_id: u64,
    pub previous_content: String,
    pub new_content: String,
    pub edited_at_unix: u64,
}

#[derive(Debug, Clone)]
pub struct SurveillanceEvent {
    pub user_id: u64,
    pub channel_id: u64,
    pub kind: &'static str,
    pub summary: String,
    pub at_unix: u64,
}

static CALL_STARTS: LazyLock<Mutex<BTreeMap<u64, u64>>> =
    LazyLock::new(|| Mutex::new(BTreeMap::new()));
static HIDDEN_ATTACHMENTS: LazyLock<Mutex<BTreeSet<u64>>> =
    LazyLock::new(|| Mutex::new(BTreeSet::new()));
static EDIT_HISTORY: LazyLock<Mutex<Vec<EditHistoryEntry>>> =
    LazyLock::new(|| Mutex::new(Vec::new()));
static SURVEILLANCE_LOG: LazyLock<Mutex<Vec<SurveillanceEvent>>> =
    LazyLock::new(|| Mutex::new(Vec::new()));
static PLUGIN_CALL_COUNTS: LazyLock<Mutex<BTreeMap<&'static str, u64>>> =
    LazyLock::new(|| Mutex::new(BTreeMap::new()));
static LOCKED_GROUPS: LazyLock<Mutex<BTreeSet<u64>>> =
    LazyLock::new(|| Mutex::new(BTreeSet::new()));
static SHARED_PERM_USERS: LazyLock<Mutex<BTreeSet<u64>>> =
    LazyLock::new(|| Mutex::new(BTreeSet::new()));
static FAKE_FRIENDS: LazyLock<Mutex<BTreeSet<u64>>> =
    LazyLock::new(|| Mutex::new(BTreeSet::new()));
static PROFILE_BACKUPS: LazyLock<Mutex<BTreeMap<String, Value>>> =
    LazyLock::new(|| Mutex::new(BTreeMap::new()));

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

// =========================================================================
// Remaining 12 Tier-1 Compatible plugins from src/darkcordplugins/
// =========================================================================

pub struct AutoClaimPlugin;
impl AutoClaimPlugin {
    pub fn looks_like_ticket_claim(content: &str) -> bool {
        let lower = content.to_ascii_lowercase();
        lower.contains("claim ticket") || lower.contains("support ticket")
    }
}
impl DarkcordPlugin for AutoClaimPlugin {
    fn id(&self) -> &'static str { "autoClaim" }
    fn name(&self) -> &'static str { "AutoClaim" }
    fn description(&self) -> &'static str { "Detects ticket-claim prompts for automatic claiming when enabled." }
}

pub struct AutoCorrectPlugin;
impl AutoCorrectPlugin {
    pub fn api_key_configured(cfg: &DarkcordConfig) -> bool {
        !cfg.get_str("autoCorrect", "groqApiKey", "").is_empty()
    }
    pub fn is_active(cfg: &DarkcordConfig) -> bool {
        cfg.get_bool("autoCorrect", "isActive", false)
    }
}
impl DarkcordPlugin for AutoCorrectPlugin {
    fn id(&self) -> &'static str { "autoCorrect" }
    fn name(&self) -> &'static str { "AutoCorrect" }
    fn description(&self) -> &'static str { "Holds Groq-backed grammar/spelling auto-correction settings." }
}

pub struct AutoReplyPlugin;
impl DarkcordPlugin for AutoReplyPlugin {
    fn id(&self) -> &'static str { "autoReply" }
    fn name(&self) -> &'static str { "AutoReply" }
    fn description(&self) -> &'static str { "Emits a configured auto-reply trigger notification on incoming messages." }
    fn on_message_received(&self, channel: u64, author: u64, _content: &str, cfg: &DarkcordConfig) -> Option<PluginNotification> {
        if !cfg.get_bool(self.id(), "active", false) {
            return None;
        }
        let user_filter = cfg.get_str(self.id(), "replyToUsers", "");
        if !user_filter.trim().is_empty() {
            let aid = author.to_string();
            if !user_filter.split(',').any(|s| s.trim() == aid) {
                return None;
            }
        }
        let ch_filter = cfg.get_str(self.id(), "replyToChannels", "");
        if !ch_filter.trim().is_empty() {
            let cid = channel.to_string();
            if !ch_filter.split(',').any(|s| s.trim() == cid) {
                return None;
            }
        }
        let raw_msgs = cfg.get_str(self.id(), "messages", "");
        let reply_text = if !raw_msgs.is_empty() {
            raw_msgs.split('|').next().unwrap_or("").trim().to_string()
        } else {
            cfg.get_str(self.id(), "message", "")
        };
        if reply_text.is_empty() {
            return None;
        }
        Some(PluginNotification {
            plugin: self.id(),
            title: format!("AutoReply ready for {author} in {channel}"),
            body: reply_text,
        })
    }
}

pub struct AutoResponderPlugin;
impl AutoResponderPlugin {
    pub fn is_active(cfg: &DarkcordConfig) -> bool {
        cfg.get_bool("autoResponder", "isActive", false)
    }
    pub fn prompt_style(cfg: &DarkcordConfig) -> String {
        let ws = cfg.get_str("autoResponder", "writingStyle", "");
        if !ws.is_empty() {
            ws
        } else {
            cfg.get_str("autoResponder", "stylePrompt", "")
        }
    }
}
impl DarkcordPlugin for AutoResponderPlugin {
    fn id(&self) -> &'static str { "autoResponder" }
    fn name(&self) -> &'static str { "AutoResponder" }
    fn description(&self) -> &'static str { "Manages AI-style DM auto-responder configuration." }
}

pub struct FastPfpPlugin;
impl FastPfpPlugin {
    pub fn is_valid_image_url(url: &str) -> bool {
        let lower = url.to_ascii_lowercase();
        (lower.starts_with("https://") || lower.starts_with("http://"))
            && (lower.contains(".png") || lower.contains(".jpg") || lower.contains(".jpeg") || lower.contains(".webp") || lower.contains(".gif"))
    }
}
impl DarkcordPlugin for FastPfpPlugin {
    fn id(&self) -> &'static str { "fastPFP" }
    fn name(&self) -> &'static str { "FastPFP" }
    fn description(&self) -> &'static str { "Validates image URLs for quick avatar/banner updates." }
}

pub struct LockGroupPlugin;
impl LockGroupPlugin {
    pub fn set_locked(channel_id: u64, locked: bool) {
        let mut set = LOCKED_GROUPS.lock();
        if locked {
            set.insert(channel_id);
        } else {
            set.remove(&channel_id);
        }
    }
    pub fn is_locked(channel_id: u64) -> bool {
        LOCKED_GROUPS.lock().contains(&channel_id)
    }
}
impl DarkcordPlugin for LockGroupPlugin {
    fn id(&self) -> &'static str { "lockGroup" }
    fn name(&self) -> &'static str { "LockGroup" }
    fn description(&self) -> &'static str { "Tracks locked group DM channel IDs." }
}

pub struct MassMentionPlugin;
impl MassMentionPlugin {
    /// Formats a list of user IDs into batched mention strings under 2000 chars.
    pub fn format_batches(user_ids: &[u64], batch_size: usize) -> Vec<String> {
        let size = batch_size.clamp(1, 20);
        user_ids
            .chunks(size)
            .map(|chunk| {
                chunk
                    .iter()
                    .map(|id| format!("<@{id}>"))
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect()
    }
}
impl DarkcordPlugin for MassMentionPlugin {
    fn id(&self) -> &'static str { "massMention" }
    fn name(&self) -> &'static str { "MassMention" }
    fn description(&self) -> &'static str { "Batches mention lists cleanly with configurable rate-limit delay." }
}

pub struct MuteAllServersPlugin;
impl MuteAllServersPlugin {
    pub fn build_mute_payload(guild_ids: &[u64]) -> Vec<(u64, bool)> {
        guild_ids.iter().map(|id| (*id, true)).collect()
    }
}
impl DarkcordPlugin for MuteAllServersPlugin {
    fn id(&self) -> &'static str { "muteAllServers" }
    fn name(&self) -> &'static str { "MuteAllServers" }
    fn description(&self) -> &'static str { "Generates bulk mute targets for joined guilds." }
}

pub struct SharePermsPlugin;
impl SharePermsPlugin {
    pub fn add_user(user_id: u64) {
        SHARED_PERM_USERS.lock().insert(user_id);
    }
    pub fn list_users() -> Vec<u64> {
        SHARED_PERM_USERS.lock().iter().copied().collect()
    }
}
impl DarkcordPlugin for SharePermsPlugin {
    fn id(&self) -> &'static str { "sharePerms" }
    fn name(&self) -> &'static str { "SharePerms" }
    fn description(&self) -> &'static str { "Tracks users included in shared permission lists." }
}

pub struct SilentDeletePlugin;
impl SilentDeletePlugin {
    pub fn placeholder(cfg: &DarkcordConfig) -> String {
        cfg.get_str("silentDelete", "placeholder", "\u{200B}")
    }
}
impl DarkcordPlugin for SilentDeletePlugin {
    fn id(&self) -> &'static str { "silentDelete" }
    fn name(&self) -> &'static str { "SilentDelete" }
    fn description(&self) -> &'static str { "Provides edit-before-delete placeholder configuration." }
}

pub struct SilentEditPlugin;
impl SilentEditPlugin {
    pub fn tag_suppressed(cfg: &DarkcordConfig) -> bool {
        cfg.is_enabled("silentEdit")
    }
}
impl DarkcordPlugin for SilentEditPlugin {
    fn id(&self) -> &'static str { "silentEdit" }
    fn name(&self) -> &'static str { "SilentEdit" }
    fn description(&self) -> &'static str { "Configures silent-edit replacement behavior." }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ValidUserBadge {
    pub key: &'static str,
    pub id: &'static str,
    pub description: &'static str,
    pub icon: &'static str,
    pub link: Option<&'static str>,
}

pub const VALID_USER_BADGES: &[ValidUserBadge] = &[
    ValidUserBadge { key: "active_developer", id: "active_developer", description: "Active Developer", icon: "6bdc42827a38498929a4920da12695d9", link: Some("https://support-dev.discord.com/hc/en-us/articles/10113997751447") },
    ValidUserBadge { key: "bug_hunter_level_1", id: "bug_hunter_level_1", description: "Discord Bug Hunter", icon: "2717692c7dca7289b35297368a940dd0", link: Some("https://support.discord.com/hc/en-us/articles/360046057772-Discord-Bugs") },
    ValidUserBadge { key: "bug_hunter_level_2", id: "bug_hunter_level_2", description: "Discord Bug Hunter", icon: "848f79194d4be5ff5f81505cbd0ce1e6", link: Some("https://support.discord.com/hc/en-us/articles/360046057772-Discord-Bugs") },
    ValidUserBadge { key: "certified_moderator", id: "certified_moderator", description: "Moderator Programs Alumni", icon: "fee1624003e2fee35cb398e125dc479b", link: Some("https://discord.com/safety") },
    ValidUserBadge { key: "discord_employee", id: "staff", description: "Discord Staff", icon: "5e74e9b61934fc1f67c65515d1f7e60d", link: Some("https://discord.com/company") },
    ValidUserBadge { key: "hypesquad", id: "hypesquad", description: "HypeSquad Events", icon: "bf01d1073931f921909045f3a39fd264", link: Some("https://discord.com/hypesquad") },
    ValidUserBadge { key: "hypesquad_online_house_1", id: "hypesquad_house_1", description: "HypeSquad Bravery", icon: "8a88d63823d8a71cd5e390baa45efa02", link: Some("https://discord.com/settings/hypesquad-online") },
    ValidUserBadge { key: "hypesquad_online_house_2", id: "hypesquad_house_2", description: "HypeSquad Brilliance", icon: "011940fd013da3f7fb926e4a1cd2e618", link: Some("https://discord.com/settings/hypesquad-online") },
    ValidUserBadge { key: "hypesquad_online_house_3", id: "hypesquad_house_3", description: "HypeSquad Balance", icon: "3aa41de486fa12454c3761e8e223442e", link: Some("https://discord.com/settings/hypesquad-online") },
    ValidUserBadge { key: "partner", id: "partner", description: "Partnered Server Owner", icon: "3f9748e53446a137a052f3454e2de41e", link: Some("https://discord.com/partners") },
    ValidUserBadge { key: "premium", id: "premium", description: "Subscriber", icon: "2ba85e8026a8614b640c2837bcdfe21b", link: Some("https://discord.com/settings/premium") },
    ValidUserBadge { key: "premium_early_supporter", id: "early_supporter", description: "Early Supporter", icon: "7060786766c9c840eb3019e725d2b358", link: Some("https://discord.com/settings/premium") },
    ValidUserBadge { key: "verified_developer", id: "verified_developer", description: "Early Verified Bot Developer", icon: "6df5892e0f35b051f8b61eace34f4967", link: None },
];

pub const VALID_USER_MAX_CONCURRENT: usize = 5;
static VALID_USER_FETCHING: LazyLock<Mutex<BTreeSet<u64>>> = LazyLock::new(|| Mutex::new(BTreeSet::new()));
static VALID_USER_CACHE: LazyLock<Mutex<BTreeMap<u64, String>>> = LazyLock::new(|| Mutex::new(BTreeMap::new()));

pub struct ValidUserPlugin;
impl ValidUserPlugin {
    pub fn format_unresolved_mention(user_id: u64) -> String {
        format!("<@{user_id}>")
    }

    pub fn lookup_badge(key: &str) -> Option<&'static ValidUserBadge> {
        let lookup = if key == "staff" { "discord_employee" } else { key };
        VALID_USER_BADGES.iter().find(|b| b.key == lookup)
    }

    pub fn begin_fetch(user_id: u64) -> bool {
        let mut set = VALID_USER_FETCHING.lock();
        if set.contains(&user_id) || set.len() >= VALID_USER_MAX_CONCURRENT {
            return false;
        }
        set.insert(user_id)
    }

    pub fn finish_fetch(user_id: u64) {
        VALID_USER_FETCHING.lock().remove(&user_id);
    }

    pub fn cache_resolved_user(user_id: u64, label: impl Into<String>) {
        VALID_USER_CACHE.lock().insert(user_id, label.into());
    }

    pub fn resolved_label(user_id: u64) -> Option<String> {
        VALID_USER_CACHE.lock().get(&user_id).cloned()
    }
}
impl DarkcordPlugin for ValidUserPlugin {
    fn id(&self) -> &'static str { "validUser" }
    fn name(&self) -> &'static str { "ValidUser" }
    fn description(&self) -> &'static str { "Fix mentions for unknown users showing up as '@unknown-user' (hover over a mention to fix it)." }
}

// =========================================================================
// Wave 1 (28 plugins): Phoenix/GPUI Hook plugins
// =========================================================================

pub struct VolumeBoosterPlugin;
impl VolumeBoosterPlugin {
    pub fn multiplier_pct(cfg: &DarkcordConfig) -> usize {
        cfg.get_usize("VolumeBooster", "multiplier", 200).clamp(0, 400)
    }
    pub fn apply_gain(sample: f32, cfg: &DarkcordConfig) -> f32 {
        let gain = Self::multiplier_pct(cfg) as f32 / 100.0;
        (sample * gain).clamp(-1.0, 1.0)
    }
}
impl DarkcordPlugin for VolumeBoosterPlugin {
    fn id(&self) -> &'static str { "VolumeBooster" }
    fn name(&self) -> &'static str { "VolumeBooster" }
    fn description(&self) -> &'static str { "Boosts per-user/stream audio gain up to 400% with clamping." }
}

pub struct AudioLimiterPlugin;
impl AudioLimiterPlugin {
    pub fn limit_sample(sample: f32, cfg: &DarkcordConfig) -> f32 {
        let ceiling = cfg.get_usize("audioLimiter", "ceilingPct", 95).clamp(10, 100) as f32 / 100.0;
        sample.clamp(-ceiling, ceiling)
    }
}
impl DarkcordPlugin for AudioLimiterPlugin {
    fn id(&self) -> &'static str { "audioLimiter" }
    fn name(&self) -> &'static str { "AudioLimiter" }
    fn description(&self) -> &'static str { "Caps incoming voice peaks to protect hearing from loud spikes." }
}

pub struct CallTimerPlugin;
impl CallTimerPlugin {
    pub fn mark_joined(channel_id: u64) {
        CALL_STARTS.lock().entry(channel_id).or_insert_with(now_unix);
    }
    pub fn mark_left(channel_id: u64) {
        CALL_STARTS.lock().remove(&channel_id);
    }
    pub fn format_elapsed(channel_id: u64) -> Option<String> {
        let start = CALL_STARTS.lock().get(&channel_id).copied()?;
        let secs = now_unix().saturating_sub(start);
        let h = secs / 3600;
        let m = (secs % 3600) / 60;
        let s = secs % 60;
        if h > 0 {
            Some(format!("{h}:{m:02}:{s:02}"))
        } else {
            Some(format!("{m:02}:{s:02}"))
        }
    }
}
impl DarkcordPlugin for CallTimerPlugin {
    fn id(&self) -> &'static str { "callTimer" }
    fn name(&self) -> &'static str { "CallTimer" }
    fn description(&self) -> &'static str { "Tracks elapsed voice call durations per channel." }
}

pub struct CancelFriendRequestPlugin;
impl CancelFriendRequestPlugin {
    pub fn rest_target(user_id: u64) -> String {
        format!("DELETE /users/@me/relationships/{user_id}")
    }
}
impl DarkcordPlugin for CancelFriendRequestPlugin {
    fn id(&self) -> &'static str { "cancelFriendRequest" }
    fn name(&self) -> &'static str { "CancelFriendRequest" }
    fn description(&self) -> &'static str { "Provides outgoing friend-request cancel endpoint helper." }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrashHandlerState {
    pub has_crashed_once: bool,
    pub is_recovering: bool,
    pub should_attempt_recover: bool,
    pub recovery_count: u64,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrashRecoveryAction {
    Disabled,
    Recovered,
    NavigatedHome,
    AlreadyCrashed,
}

static CRASH_STATE: LazyLock<Mutex<CrashHandlerState>> = LazyLock::new(|| {
    Mutex::new(CrashHandlerState {
        has_crashed_once: false,
        is_recovering: false,
        should_attempt_recover: true,
        recovery_count: 0,
        last_error: None,
    })
});

pub struct CrashHandlerPlugin;
impl CrashHandlerPlugin {
    pub fn attempt_to_prevent_crashes(cfg: &DarkcordConfig) -> bool {
        cfg.get_bool("crashHandler", "attemptToPreventCrashes", true)
    }

    pub fn attempt_to_navigate_to_home(cfg: &DarkcordConfig) -> bool {
        cfg.get_bool("crashHandler", "attemptToNavigateToHome", false)
    }

    pub fn handle_crash(error_summary: &str, cfg: &DarkcordConfig) -> CrashRecoveryAction {
        if !cfg.is_enabled("crashHandler") || !Self::attempt_to_prevent_crashes(cfg) {
            return CrashRecoveryAction::Disabled;
        }
        let mut st = CRASH_STATE.lock();
        if !st.should_attempt_recover || st.is_recovering {
            st.last_error = Some(error_summary.to_string());
            return CrashRecoveryAction::AlreadyCrashed;
        }
        st.has_crashed_once = true;
        st.is_recovering = true;
        st.recovery_count += 1;
        st.last_error = Some(error_summary.to_string());
        st.is_recovering = false;
        if Self::attempt_to_navigate_to_home(cfg) {
            CrashRecoveryAction::NavigatedHome
        } else {
            CrashRecoveryAction::Recovered
        }
    }

    pub fn reset_guard() {
        let mut st = CRASH_STATE.lock();
        st.has_crashed_once = false;
        st.is_recovering = false;
        st.should_attempt_recover = true;
        st.last_error = None;
    }

    pub fn state() -> CrashHandlerState {
        CRASH_STATE.lock().clone()
    }
}
impl DarkcordPlugin for CrashHandlerPlugin {
    fn id(&self) -> &'static str { "crashHandler" }
    fn name(&self) -> &'static str { "CrashHandler" }
    fn description(&self) -> &'static str { "Utility plugin for handling and possibly recovering from crashes without a restart." }
}

pub struct DisableCallIdlePlugin;
impl DisableCallIdlePlugin {
    pub fn keep_alive_enabled(cfg: &DarkcordConfig) -> bool {
        cfg.is_enabled("disableCallIdle")
    }
}
impl DarkcordPlugin for DisableCallIdlePlugin {
    fn id(&self) -> &'static str { "disableCallIdle" }
    fn name(&self) -> &'static str { "DisableCallIdle" }
    fn description(&self) -> &'static str { "Prevents automatic 3-minute idle disconnect in DM voice calls." }
}

pub struct HideAttachmentsPlugin;
impl HideAttachmentsPlugin {
    pub fn toggle(message_id: u64) -> bool {
        let mut set = HIDDEN_ATTACHMENTS.lock();
        if set.contains(&message_id) {
            set.remove(&message_id);
            false
        } else {
            set.insert(message_id);
            true
        }
    }
    pub fn is_hidden(message_id: u64) -> bool {
        HIDDEN_ATTACHMENTS.lock().contains(&message_id)
    }
}
impl DarkcordPlugin for HideAttachmentsPlugin {
    fn id(&self) -> &'static str { "hideAttachments" }
    fn name(&self) -> &'static str { "HideAttachments" }
    fn description(&self) -> &'static str { "Per-message toggle to hide attachments and embeds." }
}

pub struct IgnoreCallsPlugin;
impl IgnoreCallsPlugin {
    pub fn should_ignore(user_id: u64, cfg: &DarkcordConfig) -> bool {
        let uid = user_id.to_string();
        cfg.get_string_list("ignoreCalls", "users").iter().any(|s| s == &uid)
    }
}
impl DarkcordPlugin for IgnoreCallsPlugin {
    fn id(&self) -> &'static str { "ignoreCalls" }
    fn name(&self) -> &'static str { "IgnoreCalls" }
    fn description(&self) -> &'static str { "Silences incoming calls from configured user IDs." }
}

pub struct ImageLinkPlugin;
impl DarkcordPlugin for ImageLinkPlugin {
    fn id(&self) -> &'static str { "imageLink" }
    fn name(&self) -> &'static str { "ImageLink" }
    fn description(&self) -> &'static str { "Keeps raw image URLs visible even when embedded." }
}

pub struct InRolePlugin;
impl InRolePlugin {
    pub fn members_with_role(members: &[(u64, Vec<u64>)], role_id: u64) -> Vec<u64> {
        members
            .iter()
            .filter(|(_, roles)| roles.contains(&role_id))
            .map(|(uid, _)| *uid)
            .collect()
    }
}
impl DarkcordPlugin for InRolePlugin {
    fn id(&self) -> &'static str { "inRole" }
    fn name(&self) -> &'static str { "InRole" }
    fn description(&self) -> &'static str { "Filters guild member lists by role ID for /inrole queries." }
}

pub struct MessageLoggerEnhancedPlugin;
impl MessageLoggerEnhancedPlugin {
    pub fn record_edit(channel_id: u64, message_id: u64, previous_content: String, new_content: String) {
        let mut hist = EDIT_HISTORY.lock();
        hist.push(EditHistoryEntry {
            channel_id,
            message_id,
            previous_content,
            new_content,
            edited_at_unix: now_unix(),
        });
        if hist.len() > 1000 {
            let overflow = hist.len() - 1000;
            hist.drain(0..overflow);
        }
    }
    pub fn history_for(message_id: u64) -> Vec<EditHistoryEntry> {
        EDIT_HISTORY
            .lock()
            .iter()
            .filter(|e| e.message_id == message_id)
            .cloned()
            .collect()
    }
    pub fn total_entries() -> usize {
        EDIT_HISTORY.lock().len()
    }
    pub fn recent_edits(limit: usize) -> Vec<EditHistoryEntry> {
        EDIT_HISTORY.lock().iter().rev().take(limit).cloned().collect()
    }
    pub fn clear_edits() {
        EDIT_HISTORY.lock().clear();
    }
}
impl DarkcordPlugin for MessageLoggerEnhancedPlugin {
    fn id(&self) -> &'static str { "messageLoggerEnhanced" }
    fn name(&self) -> &'static str { "MessageLoggerEnhanced" }
    fn description(&self) -> &'static str { "Records message edit history and deleted-message metadata in memory." }
}

pub struct MutualScannerPlugin;
impl MutualScannerPlugin {
    pub fn find_mutuals(my_friends: &BTreeSet<u64>, target_friends: &BTreeSet<u64>) -> Vec<u64> {
        my_friends.intersection(target_friends).copied().collect()
    }
}
impl DarkcordPlugin for MutualScannerPlugin {
    fn id(&self) -> &'static str { "mutualScanner" }
    fn name(&self) -> &'static str { "MutualScanner" }
    fn description(&self) -> &'static str { "Computes mutual-friend overlap across guild members." }
}

pub struct NoDmWhileStreamingPlugin;
impl NoDmWhileStreamingPlugin {
    pub fn should_hide_dms(streaming: bool, cfg: &DarkcordConfig) -> bool {
        streaming && cfg.is_enabled("noDMWhileStreaming")
    }
}
impl DarkcordPlugin for NoDmWhileStreamingPlugin {
    fn id(&self) -> &'static str { "noDMWhileStreaming" }
    fn name(&self) -> &'static str { "NoDMWhileStreaming" }
    fn description(&self) -> &'static str { "Hides DM notifications/lists while streaming." }
}

pub struct MullvadDnsPlugin;
impl MullvadDnsPlugin {
    pub fn doh_endpoint(cfg: &DarkcordConfig) -> &'static str {
        match cfg.get_str("mullvadDNS", "profile", "mullvad").as_str() {
            "cloudflare" => "https://cloudflare-dns.com/dns-query",
            "quad9" => "https://dns.quad9.net/dns-query",
            "adguard" => "https://dns.adguard-dns.com/dns-query",
            _ => "https://dns.mullvad.net/dns-query",
        }
    }
}
impl DarkcordPlugin for MullvadDnsPlugin {
    fn id(&self) -> &'static str { "mullvadDNS" }
    fn name(&self) -> &'static str { "SecureDNS" }
    fn description(&self) -> &'static str { "Selects a DNS-over-HTTPS resolver profile (Mullvad/Cloudflare/Quad9/AdGuard)." }
}

pub struct SaveProfilePlugin;
impl SaveProfilePlugin {
    pub fn save_backup(name: &str, snapshot: Value) {
        PROFILE_BACKUPS.lock().insert(name.to_string(), snapshot);
    }
    pub fn load_backup(name: &str) -> Option<Value> {
        PROFILE_BACKUPS.lock().get(name).cloned()
    }
}
impl DarkcordPlugin for SaveProfilePlugin {
    fn id(&self) -> &'static str { "SaveProfile" }
    fn name(&self) -> &'static str { "SaveProfile" }
    fn description(&self) -> &'static str { "Stores and retrieves JSON profile backup snapshots." }
}

pub struct SaveVideosPlugin;
impl SaveVideosPlugin {
    pub fn is_media_url(url: &str) -> bool {
        let lower = url.to_ascii_lowercase();
        [".mp4", ".mov", ".webm", ".png", ".jpg", ".jpeg", ".gif", ".webp"]
            .iter()
            .any(|ext| lower.contains(ext))
    }
}
impl DarkcordPlugin for SaveVideosPlugin {
    fn id(&self) -> &'static str { "SaveVideos" }
    fn name(&self) -> &'static str { "SaveVideos" }
    fn description(&self) -> &'static str { "Filters downloadable media URLs from messages and embeds." }
}



pub struct AutoDmPlugin;
impl AutoDmPlugin {
    pub fn custom_message(cfg: &DarkcordConfig) -> String {
        cfg.get_str("autoDM", "customMessage", "")
    }
    pub fn set_custom_message(cfg: &mut DarkcordConfig, msg: &str) {
        cfg.set_value("autoDM", "customMessage", serde_json::json!(msg));
    }
}
impl DarkcordPlugin for AutoDmPlugin {
    fn id(&self) -> &'static str { "autoDM" }
    fn name(&self) -> &'static str { "Auto DM" }
    fn description(&self) -> &'static str { "Pick and insert a custom saved DM message template." }
}

pub struct FriendDmPlugin;
impl FriendDmPlugin {
    pub fn excluded_friends(cfg: &DarkcordConfig) -> Vec<String> {
        cfg.get_string_list("friendDM", "excludedFriends")
    }
    pub fn is_excluded(cfg: &DarkcordConfig, user_id: &str) -> bool {
        Self::excluded_friends(cfg).iter().any(|x| x == user_id)
    }
    pub fn toggle_excluded(cfg: &mut DarkcordConfig, user_id: &str) -> bool {
        let mut list = Self::excluded_friends(cfg);
        let added = if let Some(pos) = list.iter().position(|x| x == user_id) {
            list.remove(pos);
            false
        } else {
            list.push(user_id.to_string());
            true
        };
        cfg.set_value("friendDM", "excludedFriends", serde_json::json!(list));
        added
    }
    pub fn filter_friends<'a>(cfg: &DarkcordConfig, friend_ids: &'a [String]) -> Vec<&'a String> {
        let excluded = Self::excluded_friends(cfg);
        friend_ids.iter().filter(|id| !excluded.contains(id)).collect()
    }
}
impl DarkcordPlugin for FriendDmPlugin {
    fn id(&self) -> &'static str { "friendDM" }
    fn name(&self) -> &'static str { "Friend DM" }
    fn description(&self) -> &'static str { "Friends-only DM helper with persistent friend exclude list." }
}

pub struct DarkosQualityOfLifePlugin;
impl DarkcordPlugin for DarkosQualityOfLifePlugin {
    fn id(&self) -> &'static str { "darkosQualityOfLife" }
    fn name(&self) -> &'static str { "Darkos Quality of Life" }
    fn description(&self) -> &'static str { "Quality-of-life fixes including unmirroring self camera previews." }
}

pub struct BackpackPlugin;
impl DarkcordPlugin for BackpackPlugin {
    fn id(&self) -> &'static str { "backpack" }
    fn name(&self) -> &'static str { "Backpack" }
    fn description(&self) -> &'static str { "Packs secondary chat bar buttons into a clean collapsible overflow tray with persistent autosync." }
}

pub struct DarkcordAiPlugin;
impl DarkcordPlugin for DarkcordAiPlugin {
    fn id(&self) -> &'static str { "darkcordAI" }
    fn name(&self) -> &'static str { "Darkcord AI" }
    fn description(&self) -> &'static str { "Native AI chat workspace replacing Shop in the DM sidebar, supporting Groq and local Ollama." }
}

pub struct SurveillancePlugin;
impl SurveillancePlugin {
    pub fn watched_users(cfg: &DarkcordConfig) -> Vec<String> {
        cfg.get_string_list("Surveillance", "users")
    }
    pub fn is_watched(cfg: &DarkcordConfig, user_id: u64) -> bool {
        let uid = user_id.to_string();
        Self::watched_users(cfg).iter().any(|s| s == &uid)
    }
    pub fn toggle_watched(cfg: &mut DarkcordConfig, user_id: u64) -> bool {
        let uid = user_id.to_string();
        let mut list = Self::watched_users(cfg);
        let added = if let Some(pos) = list.iter().position(|s| s == &uid) {
            list.remove(pos);
            false
        } else {
            list.push(uid);
            true
        };
        cfg.set_value("Surveillance", "users", serde_json::json!(list));
        added
    }
    pub fn push(user_id: u64, channel_id: u64, kind: &'static str, summary: String) {
        let mut log = SURVEILLANCE_LOG.lock();
        log.push(SurveillanceEvent {
            user_id,
            channel_id,
            kind,
            summary,
            at_unix: now_unix(),
        });
        if log.len() > 500 {
            let overflow = log.len() - 500;
            log.drain(0..overflow);
        }
    }
    pub fn push_if_watched(cfg: &DarkcordConfig, user_id: u64, channel_id: u64, kind: &'static str, summary: String) {
        if cfg.is_enabled("Surveillance") && Self::is_watched(cfg, user_id) {
            Self::push(user_id, channel_id, kind, summary);
        }
    }
    pub fn recent() -> Vec<SurveillanceEvent> {
        SURVEILLANCE_LOG.lock().clone()
    }
    pub fn clear() {
        SURVEILLANCE_LOG.lock().clear();
    }
}
impl DarkcordPlugin for SurveillancePlugin {
    fn id(&self) -> &'static str { "Surveillance" }
    fn name(&self) -> &'static str { "Surveillance" }
    fn description(&self) -> &'static str { "Maintains a live ring buffer of events for monitored user IDs." }
}

#[derive(Debug, Clone, Default)]
pub struct PluginDiagStats {
    pub calls: u64,
    pub slow_calls: u64,
    pub cpu_ms: f64,
    pub max_ms: f64,
    pub heap_delta_bytes: i64,
    pub resources: u64,
    pub listeners: u64,
    pub hot_surface: &'static str,
}

impl PluginDiagStats {
    pub fn impact_score(&self) -> f64 {
        self.cpu_ms * 1.2
            + (self.slow_calls as f64) * 10.0
            + (self.max_ms * 0.5)
            + (self.heap_delta_bytes.max(0) as f64 / 1024.0) * 0.05
            + ((self.resources + self.listeners) as f64) * 2.0
    }
}

static PLUGIN_DIAG_STATS: LazyLock<Mutex<BTreeMap<&'static str, PluginDiagStats>>> =
    LazyLock::new(|| Mutex::new(BTreeMap::new()));

pub struct ClientDiagnosticsPlugin;
impl ClientDiagnosticsPlugin {
    pub fn sort_by(cfg: &DarkcordConfig) -> String {
        cfg.get_str("ClientDiagnostics", "sortBy", "impact")
    }
    pub fn show_disabled(cfg: &DarkcordConfig) -> bool {
        cfg.get_bool("ClientDiagnostics", "showDisabled", false)
    }
    pub fn show_api_plugins(cfg: &DarkcordConfig) -> bool {
        cfg.get_bool("ClientDiagnostics", "showApiPlugins", false)
    }
    pub fn refresh_ms(cfg: &DarkcordConfig) -> usize {
        cfg.get_usize("ClientDiagnostics", "refreshMs", 1000).clamp(500, 5000)
    }
    pub fn slow_call_threshold_ms(cfg: &DarkcordConfig) -> usize {
        cfg.get_usize("ClientDiagnostics", "slowCallThresholdMs", 16).clamp(8, 100)
    }
    pub fn track_memory(cfg: &DarkcordConfig) -> bool {
        cfg.get_bool("ClientDiagnostics", "trackMemory", true)
    }
    pub fn lag_notifications(cfg: &DarkcordConfig) -> bool {
        cfg.get_bool("ClientDiagnostics", "lagNotifications", true)
    }

    pub fn record_call(plugin_id: &'static str) {
        *PLUGIN_CALL_COUNTS.lock().entry(plugin_id).or_insert(0) += 1;
        let mut map = PLUGIN_DIAG_STATS.lock();
        let entry = map.entry(plugin_id).or_default();
        entry.calls += 1;
    }

    pub fn record_sample(
        plugin_id: &'static str,
        duration_ms: f64,
        heap_delta_bytes: i64,
        surface: &'static str,
        cfg: &DarkcordConfig,
    ) {
        *PLUGIN_CALL_COUNTS.lock().entry(plugin_id).or_insert(0) += 1;
        let threshold = Self::slow_call_threshold_ms(cfg) as f64;
        let track_mem = Self::track_memory(cfg);
        let mut map = PLUGIN_DIAG_STATS.lock();
        let entry = map.entry(plugin_id).or_default();
        entry.calls += 1;
        entry.cpu_ms += duration_ms.max(0.0);
        if duration_ms > entry.max_ms {
            entry.max_ms = duration_ms;
            entry.hot_surface = surface;
        }
        if duration_ms >= threshold {
            entry.slow_calls += 1;
        }
        if track_mem && heap_delta_bytes > 0 {
            entry.heap_delta_bytes = entry.heap_delta_bytes.saturating_add(heap_delta_bytes);
        }
    }

    pub fn reset() {
        PLUGIN_CALL_COUNTS.lock().clear();
        PLUGIN_DIAG_STATS.lock().clear();
    }

    pub fn snapshot() -> Vec<(&'static str, u64)> {
        PLUGIN_CALL_COUNTS.lock().iter().map(|(k, v)| (*k, *v)).collect()
    }

    pub fn detailed_snapshot(cfg: &DarkcordConfig) -> Vec<(&'static str, PluginDiagStats)> {
        let mut rows: Vec<(&'static str, PluginDiagStats)> = PLUGIN_DIAG_STATS
            .lock()
            .iter()
            .map(|(k, v)| (*k, v.clone()))
            .collect();
        match Self::sort_by(cfg).as_str() {
            "cpu" => rows.sort_by(|a, b| b.1.cpu_ms.total_cmp(&a.1.cpu_ms)),
            "memory" => rows.sort_by(|a, b| b.1.heap_delta_bytes.cmp(&a.1.heap_delta_bytes)),
            "calls" => rows.sort_by(|a, b| b.1.calls.cmp(&a.1.calls)),
            "resources" => rows.sort_by(|a, b| (b.1.resources + b.1.listeners).cmp(&(a.1.resources + a.1.listeners))),
            _ => rows.sort_by(|a, b| b.1.impact_score().total_cmp(&a.1.impact_score())),
        }
        rows
    }

    pub fn total_calls() -> u64 {
        PLUGIN_CALL_COUNTS.lock().values().sum()
    }
}
impl DarkcordPlugin for ClientDiagnosticsPlugin {
    fn id(&self) -> &'static str { "ClientDiagnostics" }
    fn name(&self) -> &'static str { "ClientDiagnostics" }
    fn description(&self) -> &'static str { "Profiles plugin CPU time, calls, slow spikes, heap delta, and active resources." }
}

pub struct AutoTranslateDarkcordPlugin;
impl AutoTranslateDarkcordPlugin {
    pub fn target_lang(cfg: &DarkcordConfig) -> String {
        cfg.get_str("autoTranslateDarkcord", "targetLang", "en")
    }
}
impl DarkcordPlugin for AutoTranslateDarkcordPlugin {
    fn id(&self) -> &'static str { "autoTranslateDarkcord" }
    fn name(&self) -> &'static str { "AutoTranslateDarkcord" }
    fn description(&self) -> &'static str { "Stores target language configuration for message translation hooks." }
}

pub struct BigFileUploadPlugin;
impl BigFileUploadPlugin {
    pub fn uploader_endpoint(cfg: &DarkcordConfig) -> String {
        match cfg.get_str("bigFileUpload", "service", "catbox").as_str() {
            "gofile" => "https://api.gofile.io/uploadFile".to_string(),
            "custom" => cfg.get_str("bigFileUpload", "customUrl", ""),
            _ => "https://catbox.moe/user/api.php".to_string(),
        }
    }
}
impl DarkcordPlugin for BigFileUploadPlugin {
    fn id(&self) -> &'static str { "bigFileUpload" }
    fn name(&self) -> &'static str { "BigFileUpload" }
    fn description(&self) -> &'static str { "Selects external uploader endpoints for oversized attachments." }
}

pub struct ClearDmsPlugin;
impl DarkcordPlugin for ClearDmsPlugin {
    fn id(&self) -> &'static str { "ClearDMs" }
    fn name(&self) -> &'static str { "ClearDMs" }
    fn description(&self) -> &'static str { "Hook descriptor for batch-closing DM channels." }
}

pub struct ClearGroupsPlugin;
impl DarkcordPlugin for ClearGroupsPlugin {
    fn id(&self) -> &'static str { "ClearGroups" }
    fn name(&self) -> &'static str { "ClearGroups" }
    fn description(&self) -> &'static str { "Hook descriptor for batch-leaving group DM channels." }
}

pub struct FakeDeafenMutePlugin;
impl FakeDeafenMutePlugin {
    pub fn fake_mute(cfg: &DarkcordConfig) -> bool {
        cfg.get_bool("FakeDeafenMute", "fakeMute", false)
    }
    pub fn fake_deafen(cfg: &DarkcordConfig) -> bool {
        cfg.get_bool("FakeDeafenMute", "fakeDeafen", false)
    }
    pub fn follow_user_id(cfg: &DarkcordConfig) -> String {
        cfg.get_str("FakeDeafenMute", "followUserId", "")
    }
    pub fn set_follow_user_id(cfg: &mut DarkcordConfig, user_id: &str) {
        cfg.set_value("FakeDeafenMute", "followUserId", serde_json::json!(user_id));
    }
}
impl DarkcordPlugin for FakeDeafenMutePlugin {
    fn id(&self) -> &'static str { "FakeDeafenMute" }
    fn name(&self) -> &'static str { "FakeDeafenMute" }
    fn description(&self) -> &'static str { "Stores local fake-mute and fake-deafen voice state flags." }
}

pub struct FakeFriendsPlugin;
impl FakeFriendsPlugin {
    pub fn add(user_id: u64) {
        FAKE_FRIENDS.lock().insert(user_id);
    }
    pub fn list() -> Vec<u64> {
        FAKE_FRIENDS.lock().iter().copied().collect()
    }
    pub fn remove(user_id: u64) {
        FAKE_FRIENDS.lock().remove(&user_id);
    }
    pub fn clear() {
        FAKE_FRIENDS.lock().clear();
    }
    fn toggle_list_key(cfg: &mut DarkcordConfig, key: &str, user_id: u64) -> bool {
        let uid = user_id.to_string();
        let mut list = cfg.get_string_list("fakeFriends", key);
        let added = if let Some(pos) = list.iter().position(|s| s == &uid) {
            list.remove(pos);
            false
        } else {
            list.push(uid);
            true
        };
        cfg.set_value("fakeFriends", key, serde_json::json!(list));
        added
    }
    fn in_list_key(cfg: &DarkcordConfig, key: &str, user_id: u64) -> bool {
        let uid = user_id.to_string();
        cfg.get_string_list("fakeFriends", key).iter().any(|s| s == &uid)
    }
    pub fn friends_cfg(cfg: &DarkcordConfig) -> Vec<u64> {
        cfg.get_string_list("fakeFriends", "friends")
            .into_iter()
            .filter_map(|s| s.parse::<u64>().ok())
            .collect()
    }
    pub fn incoming_requests_cfg(cfg: &DarkcordConfig) -> Vec<u64> {
        cfg.get_string_list("fakeFriends", "incomingRequests")
            .into_iter()
            .filter_map(|s| s.parse::<u64>().ok())
            .collect()
    }
    pub fn outgoing_requests_cfg(cfg: &DarkcordConfig) -> Vec<u64> {
        cfg.get_string_list("fakeFriends", "outgoingRequests")
            .into_iter()
            .filter_map(|s| s.parse::<u64>().ok())
            .collect()
    }
    pub fn is_friend_cfg(cfg: &DarkcordConfig, user_id: u64) -> bool {
        Self::in_list_key(cfg, "friends", user_id)
    }
    pub fn toggle_friend_cfg(cfg: &mut DarkcordConfig, user_id: u64) -> bool {
        let added = Self::toggle_list_key(cfg, "friends", user_id);
        if added {
            FAKE_FRIENDS.lock().insert(user_id);
        } else {
            FAKE_FRIENDS.lock().remove(&user_id);
        }
        added
    }
    pub fn is_incoming_request_cfg(cfg: &DarkcordConfig, user_id: u64) -> bool {
        Self::in_list_key(cfg, "incomingRequests", user_id)
    }
    pub fn toggle_incoming_request_cfg(cfg: &mut DarkcordConfig, user_id: u64) -> bool {
        Self::toggle_list_key(cfg, "incomingRequests", user_id)
    }
    pub fn is_outgoing_request_cfg(cfg: &DarkcordConfig, user_id: u64) -> bool {
        Self::in_list_key(cfg, "outgoingRequests", user_id)
    }
    pub fn toggle_outgoing_request_cfg(cfg: &mut DarkcordConfig, user_id: u64) -> bool {
        Self::toggle_list_key(cfg, "outgoingRequests", user_id)
    }
}
impl DarkcordPlugin for FakeFriendsPlugin {
    fn id(&self) -> &'static str { "fakeFriends" }
    fn name(&self) -> &'static str { "FakeFriends" }
    fn description(&self) -> &'static str { "Maintains a local simulated friends list." }
}

pub struct FakeAccountPlugin;
impl FakeAccountPlugin {
    pub fn switcher_users(cfg: &DarkcordConfig) -> Vec<String> {
        cfg.get_string_list("fakeAccount", "switcherUsers")
    }
    pub fn is_in_switcher(cfg: &DarkcordConfig, user_id: u64) -> bool {
        let uid = user_id.to_string();
        Self::switcher_users(cfg).iter().any(|s| s == &uid)
    }
    pub fn toggle_switcher(cfg: &mut DarkcordConfig, user_id: u64) -> bool {
        let uid = user_id.to_string();
        let mut list = Self::switcher_users(cfg);
        if let Some(pos) = list.iter().position(|s| s == &uid) {
            list.remove(pos);
            cfg.set_value("fakeAccount", "switcherUsers", serde_json::json!(list));
            false
        } else {
            list.push(uid);
            cfg.set_value("fakeAccount", "switcherUsers", serde_json::json!(list));
            true
        }
    }
    pub fn save_profile(
        cfg: &mut DarkcordConfig,
        user_id: u64,
        username: String,
        display_name: String,
        avatar_url: Option<String>,
    ) {
        let key = format!("profile_{user_id}");
        cfg.set_value(
            "fakeAccount",
            &key,
            serde_json::json!({
                "id": user_id.to_string(),
                "username": username,
                "display_name": display_name,
                "avatar_url": avatar_url,
            }),
        );
    }
    pub fn get_profile(cfg: &DarkcordConfig, user_id: u64) -> Option<(String, String, Option<String>)> {
        let key = format!("profile_{user_id}");
        let val = cfg.get_value("fakeAccount", &key)?;
        let owned: serde_json::Value;
        let v = match val {
            serde_json::Value::Object(_) => val,
            serde_json::Value::String(raw) if !raw.is_empty() => {
                owned = serde_json::from_str(raw).ok()?;
                &owned
            }
            _ => return None,
        };
        let username = v.get("username")?.as_str()?.to_string();
        let display_name = v.get("display_name").and_then(|x| x.as_str()).unwrap_or(&username).to_string();
        let avatar_url = v.get("avatar_url").and_then(|x| x.as_str()).map(|s| s.to_string());
        Some((username, display_name, avatar_url))
    }
    pub fn active_fake_id(cfg: &DarkcordConfig) -> Option<u64> {
        let s = cfg.get_str("fakeAccount", "activeFakeId", "");
        s.parse::<u64>().ok()
    }
    pub fn set_active_fake_id(cfg: &mut DarkcordConfig, user_id: Option<u64>) {
        match user_id {
            Some(id) => cfg.set_value("fakeAccount", "activeFakeId", serde_json::json!(id.to_string())),
            None => cfg.set_value("fakeAccount", "activeFakeId", serde_json::json!("")),
        }
    }
    pub fn clear_switcher(cfg: &mut DarkcordConfig) {
        cfg.set_value("fakeAccount", "switcherUsers", serde_json::json!([]));
        cfg.set_value("fakeAccount", "activeFakeId", serde_json::json!(""));
    }
}
impl DarkcordPlugin for FakeAccountPlugin {
    fn id(&self) -> &'static str { "fakeAccount" }
    fn name(&self) -> &'static str { "FakeSwitcher" }
    fn description(&self) -> &'static str { "Stores local profile-switcher visual override preferences." }
}

pub struct FixScreensharePlugin;
impl DarkcordPlugin for FixScreensharePlugin {
    fn id(&self) -> &'static str { "fixScreenshare" }
    fn name(&self) -> &'static str { "FixScreenshare" }
    fn description(&self) -> &'static str { "Flags screenshare re-initialization guard state." }
}

pub struct AutoStealAvatarPlugin;
impl AutoStealAvatarPlugin {
    pub fn cache_dir(cfg: &DarkcordConfig) -> String {
        let custom = cfg.get_str("autoStealAvatar", "customFolder", "");
        if !custom.trim().is_empty() {
            custom
        } else {
            "DarkcordAvatarCache".to_string()
        }
    }
    pub fn save_on_enable(cfg: &DarkcordConfig) -> bool {
        cfg.get_bool("autoStealAvatar", "saveOnEnable", true)
    }
    pub fn track_server_avatars(cfg: &DarkcordConfig) -> bool {
        cfg.get_bool("autoStealAvatar", "trackServerAvatars", true)
    }
    pub fn notify_on_save(cfg: &DarkcordConfig) -> bool {
        cfg.get_bool("autoStealAvatar", "notifyOnSave", true)
    }
    pub fn is_tracked(cfg: &DarkcordConfig, user_id: u64) -> bool {
        let uid = user_id.to_string();
        cfg.get_string_list("autoStealAvatar", "trackedUsers")
            .iter()
            .any(|s| s == &uid)
    }
    pub fn toggle_tracked(cfg: &mut DarkcordConfig, user_id: u64) -> bool {
        let uid = user_id.to_string();
        let mut list = cfg.get_string_list("autoStealAvatar", "trackedUsers");
        if let Some(pos) = list.iter().position(|s| s == &uid) {
            list.remove(pos);
            cfg.set_value("autoStealAvatar", "trackedUsers", serde_json::json!(list));
            false
        } else {
            list.push(uid);
            cfg.set_value("autoStealAvatar", "trackedUsers", serde_json::json!(list));
            true
        }
    }
}
impl DarkcordPlugin for AutoStealAvatarPlugin {
    fn id(&self) -> &'static str { "autoStealAvatar" }
    fn name(&self) -> &'static str { "AutoStealAvatar" }
    fn description(&self) -> &'static str { "Stores avatar cache folder configuration." }
}

pub struct EquicordHelperPlugin;
impl DarkcordPlugin for EquicordHelperPlugin {
    fn id(&self) -> &'static str { "equicordHelper" }
    fn name(&self) -> &'static str { "DarkcordHelper" }
    fn description(&self) -> &'static str { "Central helper flags for camera mirror and crash protection." }
}


#[derive(Debug, Clone)]
pub struct VoiceSessionRecord {
    pub guild_id: Option<u64>,
    pub channel_id: u64,
    pub started_unix: u64,
    pub ended_unix: Option<u64>,
    pub participants: std::collections::BTreeSet<u64>,
}

static ACTIVE_VOICE_SESSIONS: LazyLock<Mutex<std::collections::BTreeMap<u64, VoiceSessionRecord>>> =
    LazyLock::new(|| Mutex::new(std::collections::BTreeMap::new()));
static VOICE_SESSION_HISTORY: LazyLock<Mutex<Vec<VoiceSessionRecord>>> =
    LazyLock::new(|| Mutex::new(Vec::new()));
static VOICE_USER_CHANNEL: LazyLock<Mutex<std::collections::BTreeMap<u64, u64>>> =
    LazyLock::new(|| Mutex::new(std::collections::BTreeMap::new()));

pub struct VoiceSessionsPlugin;
impl VoiceSessionsPlugin {
    fn history_path() -> std::path::PathBuf {
        crate::darkcord_data_dir().join("voice_sessions.json")
    }
    pub fn load_history() {
        let p = Self::history_path();
        let Ok(raw) = std::fs::read_to_string(&p) else { return; };
        let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else { return; };
        let Some(arr) = val.as_array() else { return; };
        let mut out = Vec::new();
        for item in arr {
            let Some(channel_id) = item.get("channel_id").and_then(|v| v.as_u64()) else { continue; };
            let Some(started_unix) = item.get("started_unix").and_then(|v| v.as_u64()) else { continue; };
            let guild_id = item.get("guild_id").and_then(|v| v.as_u64());
            let ended_unix = item.get("ended_unix").and_then(|v| v.as_u64());
            let mut participants = std::collections::BTreeSet::new();
            if let Some(ps) = item.get("participants").and_then(|v| v.as_array()) {
                for p_id in ps.iter().filter_map(|x| x.as_u64()) {
                    participants.insert(p_id);
                }
            }
            out.push(VoiceSessionRecord { guild_id, channel_id, started_unix, ended_unix, participants });
        }
        *VOICE_SESSION_HISTORY.lock() = out;
    }
    fn save_history() {
        let dir = crate::darkcord_data_dir();
        let _ = std::fs::create_dir_all(&dir);
        let list = VOICE_SESSION_HISTORY.lock().clone();
        let arr: Vec<serde_json::Value> = list
            .into_iter()
            .map(|r| {
                let ps: Vec<u64> = r.participants.into_iter().collect();
                serde_json::json!({
                    "guild_id": r.guild_id,
                    "channel_id": r.channel_id,
                    "started_unix": r.started_unix,
                    "ended_unix": r.ended_unix,
                    "participants": ps,
                })
            })
            .collect();
        if let Ok(json) = serde_json::to_string_pretty(&arr) {
            let _ = std::fs::write(Self::history_path(), json);
        }
    }
    pub fn record_voice_state(guild_id: Option<u64>, channel_id: Option<u64>, user_id: u64) {
        let now = now_unix();
        let mut user_map = VOICE_USER_CHANNEL.lock();
        let prev_ch = user_map.get(&user_id).copied();
        if prev_ch == channel_id {
            return;
        }
        let mut active = ACTIVE_VOICE_SESSIONS.lock();
        let mut ended_any = false;
        if let Some(old_ch) = prev_ch {
            if let Some(sess) = active.get_mut(&old_ch) {
                sess.participants.remove(&user_id);
                if sess.participants.is_empty() {
                    if let Some(mut done) = active.remove(&old_ch) {
                        done.ended_unix = Some(now);
                        let mut hist = VOICE_SESSION_HISTORY.lock();
                        hist.push(done);
                        if hist.len() > 200 {
                            let overflow = hist.len() - 200;
                            hist.drain(0..overflow);
                        }
                        ended_any = true;
                    }
                }
            }
        }
        if let Some(new_ch) = channel_id {
            user_map.insert(user_id, new_ch);
            let sess = active.entry(new_ch).or_insert_with(|| VoiceSessionRecord {
                guild_id,
                channel_id: new_ch,
                started_unix: now,
                ended_unix: None,
                participants: std::collections::BTreeSet::new(),
            });
            sess.participants.insert(user_id);
        } else {
            user_map.remove(&user_id);
        }
        drop(active);
        drop(user_map);
        if ended_any {
            Self::save_history();
        }
    }
    pub fn active_sessions() -> Vec<VoiceSessionRecord> {
        ACTIVE_VOICE_SESSIONS.lock().values().cloned().collect()
    }
    pub fn history_sessions() -> Vec<VoiceSessionRecord> {
        let mut hist = VOICE_SESSION_HISTORY.lock();
        if hist.is_empty() {
            drop(hist);
            Self::load_history();
            hist = VOICE_SESSION_HISTORY.lock();
        }
        hist.clone()
    }
    pub fn clear_history() {
        VOICE_SESSION_HISTORY.lock().clear();
        Self::save_history();
    }
}
impl DarkcordPlugin for VoiceSessionsPlugin {
    fn id(&self) -> &'static str { "voiceSessions" }
    fn name(&self) -> &'static str { "VoiceSessions" }
    fn description(&self) -> &'static str { "Tracks active and past voice channel sessions, participants, and call durations." }
}


pub struct PermissionsViewerPlugin;
impl PermissionsViewerPlugin {
    pub const FLAGS: &'static [(u64, &'static str)] = &[
        (1 << 0, "Create Instant Invite"),
        (1 << 1, "Kick Members"),
        (1 << 2, "Ban Members"),
        (1 << 3, "Administrator"),
        (1 << 4, "Manage Channels"),
        (1 << 5, "Manage Server"),
        (1 << 6, "Add Reactions"),
        (1 << 7, "View Audit Log"),
        (1 << 8, "Priority Speaker"),
        (1 << 9, "Stream"),
        (1 << 10, "View Channels"),
        (1 << 11, "Send Messages"),
        (1 << 12, "Send TTS Messages"),
        (1 << 13, "Manage Messages"),
        (1 << 14, "Embed Links"),
        (1 << 15, "Attach Files"),
        (1 << 16, "Read Message History"),
        (1 << 17, "Mention Everyone"),
        (1 << 18, "Use External Emojis"),
        (1 << 19, "View Server Insights"),
        (1 << 20, "Connect"),
        (1 << 21, "Speak"),
        (1 << 22, "Mute Members"),
        (1 << 23, "Deafen Members"),
        (1 << 24, "Move Members"),
        (1 << 25, "Use Voice Activity"),
        (1 << 26, "Change Nickname"),
        (1 << 27, "Manage Nicknames"),
        (1 << 28, "Manage Roles"),
        (1 << 29, "Manage Webhooks"),
        (1 << 30, "Manage Expressions"),
        (1 << 31, "Use Application Commands"),
        (1 << 34, "Manage Threads"),
        (1 << 35, "Create Public Threads"),
        (1 << 36, "Create Private Threads"),
        (1 << 37, "Use External Stickers"),
        (1 << 38, "Send Messages in Threads"),
        (1 << 40, "Moderate Members"),
    ];
    pub fn decode(bits: u64) -> Vec<&'static str> {
        if bits & (1 << 3) != 0 {
            let mut out = vec!["Administrator (grants all permissions)"];
            for &(flag, name) in Self::FLAGS {
                if flag != (1 << 3) && (bits & flag) != 0 {
                    out.push(name);
                }
            }
            return out;
        }
        Self::FLAGS
            .iter()
            .filter(|&&(flag, _)| (bits & flag) != 0)
            .map(|&(_, name)| name)
            .collect()
    }
    pub fn format_summary(bits: u64, is_owner: bool) -> String {
        let decoded = Self::decode(bits);
        let header = if is_owner {
            format!("Owner: Yes  |  Bitfield: {bits} (0x{bits:X})")
        } else {
            format!("Bitfield: {bits} (0x{bits:X})")
        };
        if decoded.is_empty() {
            format!("{header}

No granted permissions detected in bitfield.")
        } else {
            format!(
                "{header}

Granted ({}):
{}",
                decoded.len(),
                decoded.iter().map(|n| format!("  ✓ {n}")).collect::<Vec<_>>().join("
")
            )
        }
    }
}
impl DarkcordPlugin for PermissionsViewerPlugin {
    fn id(&self) -> &'static str { "permissionsViewer" }
    fn name(&self) -> &'static str { "PermissionsViewer" }
    fn description(&self) -> &'static str { "View decoded permissions for users, channels, and servers." }
}

pub fn hook_plugins() -> Vec<Box<dyn DarkcordPlugin>> {
    vec![
        // 12 remaining Tier-1 Compatible plugins
        Box::new(AutoClaimPlugin),
        Box::new(AutoCorrectPlugin),
        Box::new(AutoReplyPlugin),
        Box::new(AutoResponderPlugin),
        Box::new(FastPfpPlugin),
        Box::new(LockGroupPlugin),
        Box::new(MassMentionPlugin),
        Box::new(MuteAllServersPlugin),
        Box::new(SharePermsPlugin),
        Box::new(SilentDeletePlugin),
        Box::new(SilentEditPlugin),
        Box::new(ValidUserPlugin),
        // 28 Wave-1 Phoenix/GPUI Hook plugins
        Box::new(VolumeBoosterPlugin),
        Box::new(AudioLimiterPlugin),
        Box::new(CallTimerPlugin),
        Box::new(CancelFriendRequestPlugin),
        Box::new(CrashHandlerPlugin),
        Box::new(DisableCallIdlePlugin),
        Box::new(HideAttachmentsPlugin),
        Box::new(IgnoreCallsPlugin),
        Box::new(ImageLinkPlugin),
        Box::new(InRolePlugin),
        Box::new(MessageLoggerEnhancedPlugin),
        Box::new(MutualScannerPlugin),
        Box::new(NoDmWhileStreamingPlugin),
        Box::new(MullvadDnsPlugin),
        Box::new(SaveProfilePlugin),
        Box::new(SaveVideosPlugin),
        Box::new(AutoDmPlugin),
        Box::new(FriendDmPlugin),
        Box::new(DarkosQualityOfLifePlugin),
        Box::new(BackpackPlugin),
        Box::new(DarkcordAiPlugin),
        Box::new(SurveillancePlugin),
        Box::new(VoiceSessionsPlugin),
        Box::new(PermissionsViewerPlugin),
        Box::new(ClientDiagnosticsPlugin),
        Box::new(AutoTranslateDarkcordPlugin),
        Box::new(BigFileUploadPlugin),
        Box::new(ClearDmsPlugin),
        Box::new(ClearGroupsPlugin),
        Box::new(FakeDeafenMutePlugin),
        Box::new(FakeFriendsPlugin),
        Box::new(FakeAccountPlugin),
        Box::new(FixScreensharePlugin),
        Box::new(AutoStealAvatarPlugin),
        Box::new(EquicordHelperPlugin),
    ]
}
