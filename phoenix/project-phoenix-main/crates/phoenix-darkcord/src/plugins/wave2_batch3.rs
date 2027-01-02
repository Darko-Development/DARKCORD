//! Wave-2 Batch 3: 36 real Rust implementations promoted from `wave2.rs`
//! descriptor stubs into functional `DarkcordPlugin` implementations.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use parking_lot::Mutex;

use crate::{DarkcordConfig, DarkcordPlugin};

// ---------------------------------------------------------------------------
// 1. channelWallpaper
// ---------------------------------------------------------------------------
pub struct ChannelWallpaperPlugin;

static WALLPAPERS: LazyLock<Mutex<HashMap<u64, String>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

impl ChannelWallpaperPlugin {
    pub fn set(channel_id: u64, url: impl Into<String>) {
        WALLPAPERS.lock().insert(channel_id, url.into());
    }
    pub fn get(channel_id: u64) -> Option<String> {
        WALLPAPERS.lock().get(&channel_id).cloned()
    }
    pub fn remove(channel_id: u64) -> Option<String> {
        WALLPAPERS.lock().remove(&channel_id)
    }
}

impl DarkcordPlugin for ChannelWallpaperPlugin {
    fn id(&self) -> &'static str { "channelWallpaper" }
    fn name(&self) -> &'static str { "ChannelWallpaper" }
    fn description(&self) -> &'static str { "Stores custom wallpaper URLs per channel." }
}

// ---------------------------------------------------------------------------
// 2. cursorMacOS
// ---------------------------------------------------------------------------
pub struct CursorMacOsPlugin;

impl CursorMacOsPlugin {
    pub fn style(cfg: &DarkcordConfig) -> String {
        cfg.get_str("cursorMacOS", "style", "macos")
    }
}

impl DarkcordPlugin for CursorMacOsPlugin {
    fn id(&self) -> &'static str { "cursorMacOS" }
    fn name(&self) -> &'static str { "CursorMacOS" }
    fn description(&self) -> &'static str { "Selects macOS-style cursor preference for the client." }
}

// ---------------------------------------------------------------------------
// 3. gifConvertor
// ---------------------------------------------------------------------------
pub struct GifConvertorPlugin;

impl GifConvertorPlugin {
    pub fn build_ffmpeg_args(input: &str, output: &str, fps: u32, width: u32) -> Vec<String> {
        let f = fps.clamp(1, 50);
        let w = width.clamp(64, 1920);
        vec![
            "-y".to_string(),
            "-i".to_string(),
            input.to_string(),
            "-vf".to_string(),
            format!("fps={f},scale={w}:-1:flags=lanczos"),
            output.to_string(),
        ]
    }
}

impl DarkcordPlugin for GifConvertorPlugin {
    fn id(&self) -> &'static str { "gifConvertor" }
    fn name(&self) -> &'static str { "GifConvertor" }
    fn description(&self) -> &'static str { "Builds ffmpeg conversion arguments to turn images or videos into GIFs." }
}

// ---------------------------------------------------------------------------
// 4. messageCleaner
// ---------------------------------------------------------------------------
pub struct MessageCleanerPlugin;

impl MessageCleanerPlugin {
    pub const DELAY_OPTIONS_MS: &'static [u64] = &[800, 1200, 1500, 2000, 3000, 5000, 10000, 15000, 30000];

    pub fn delete_delay_ms(cfg: &DarkcordConfig) -> u64 {
        let raw = cfg.get_usize("messageCleaner", "deleteDelayMs", 800) as u64;
        raw.max(800)
    }

    pub fn filter_matching<'a>(
        messages: &'a [(u64, u64, String)],
        author_id: Option<u64>,
        contains: Option<&str>,
    ) -> Vec<u64> {
        let needle = contains.map(|s| s.to_ascii_lowercase());
        messages
            .iter()
            .filter(|(_, author, _)| author_id.map_or(true, |target| *author == target))
            .filter(|(_, _, text)| {
                needle
                    .as_deref()
                    .map_or(true, |n| text.to_ascii_lowercase().contains(n))
            })
            .map(|(id, _, _)| *id)
            .collect()
    }
}

impl DarkcordPlugin for MessageCleanerPlugin {
    fn id(&self) -> &'static str { "messageCleaner" }
    fn name(&self) -> &'static str { "MessageCleaner" }
    fn description(&self) -> &'static str { "Filters message sets by author and keyword with configurable delete delay (0.8s-30s)." }
}

// ---------------------------------------------------------------------------
// 5. noUnblockToJump
// ---------------------------------------------------------------------------
pub struct NoUnblockToJumpPlugin;

impl NoUnblockToJumpPlugin {
    pub fn allow_direct_jump(cfg: &DarkcordConfig) -> bool {
        cfg.is_enabled("noUnblockToJump")
    }
}

impl DarkcordPlugin for NoUnblockToJumpPlugin {
    fn id(&self) -> &'static str { "noUnblockToJump" }
    fn name(&self) -> &'static str { "NoUnblockToJump" }
    fn description(&self) -> &'static str { "Allows jumping to blocked or ignored users' messages without unblocking." }
}

// ---------------------------------------------------------------------------
// 6. overlayFix
// ---------------------------------------------------------------------------
pub struct OverlayFixPlugin;

impl OverlayFixPlugin {
    pub fn process_alias(cfg: &DarkcordConfig) -> &'static str {
        if cfg.is_enabled("overlayFix") { "discord.exe" } else { "discord-phoenix.exe" }
    }
}

impl DarkcordPlugin for OverlayFixPlugin {
    fn id(&self) -> &'static str { "overlayFix" }
    fn name(&self) -> &'static str { "OverlayFix" }
    fn description(&self) -> &'static str { "Provides overlay process alias compatibility settings." }
}

// ---------------------------------------------------------------------------
// 7. serverBadges
// ---------------------------------------------------------------------------
pub struct ServerBadgesPlugin;

impl ServerBadgesPlugin {
    pub fn labels_for_flags(features: &[&str]) -> Vec<&'static str> {
        let mut out = Vec::new();
        for f in features {
            match *f {
                "PARTNERED" => out.push("Partnered Server"),
                "VERIFIED" => out.push("Verified"),
                "COMMUNITY" => out.push("Community"),
                "DISCOVERABLE" => out.push("Discoverable"),
                _ => {}
            }
        }
        out
    }
}

impl DarkcordPlugin for ServerBadgesPlugin {
    fn id(&self) -> &'static str { "serverBadges" }
    fn name(&self) -> &'static str { "ServerBadges" }
    fn description(&self) -> &'static str { "Maps Discord guild feature flags to readable badge labels." }
}

// ---------------------------------------------------------------------------
// 8. showHiddenThings
// ---------------------------------------------------------------------------
pub struct ShowHiddenThingsPlugin;

impl ShowHiddenThingsPlugin {
    pub fn show_timeouts(cfg: &DarkcordConfig) -> bool {
        cfg.is_enabled("showHiddenThings") && cfg.get_bool("showHiddenThings", "showTimeouts", true)
    }
    pub fn show_invites_paused(cfg: &DarkcordConfig) -> bool {
        cfg.is_enabled("showHiddenThings") && cfg.get_bool("showHiddenThings", "showInvitesPaused", true)
    }
    pub fn show_mod_view(cfg: &DarkcordConfig) -> bool {
        cfg.is_enabled("showHiddenThings") && cfg.get_bool("showHiddenThings", "showModView", true)
    }
}

impl DarkcordPlugin for ShowHiddenThingsPlugin {
    fn id(&self) -> &'static str { "showHiddenThings" }
    fn name(&self) -> &'static str { "ShowHiddenThings" }
    fn description(&self) -> &'static str { "Exposes hidden metadata and moderator-only indicators when available." }
}

// ---------------------------------------------------------------------------
// 9. silentCall
// ---------------------------------------------------------------------------
pub struct SilentCallPlugin;

impl SilentCallPlugin {
    pub fn suppress_ring(cfg: &DarkcordConfig) -> bool {
        cfg.is_enabled("silentCall") && cfg.get_bool("silentCall", "dontRing", true)
    }
}

impl DarkcordPlugin for SilentCallPlugin {
    fn id(&self) -> &'static str { "silentCall" }
    fn name(&self) -> &'static str { "SilentCall" }
    fn description(&self) -> &'static str { "Starts voice calls silently without ringing the recipient." }
}

// ---------------------------------------------------------------------------
// 10. spotifyCrack
// ---------------------------------------------------------------------------
pub struct SpotifyCrackPlugin;

impl SpotifyCrackPlugin {
    pub fn should_disable_auto_pause(cfg: &DarkcordConfig) -> bool {
        cfg.is_enabled("spotifyCrack") && cfg.get_bool("spotifyCrack", "noSpotifyAutoPause", true)
    }
}

impl DarkcordPlugin for SpotifyCrackPlugin {
    fn id(&self) -> &'static str { "spotifyCrack" }
    fn name(&self) -> &'static str { "SpotifyCrack" }
    fn description(&self) -> &'static str { "Disables automatic Spotify pause while speaking in voice." }
}

// ---------------------------------------------------------------------------
// 11. streamProof
// ---------------------------------------------------------------------------
pub struct StreamProofPlugin;

static STREAM_PROOF_ACTIVE: LazyLock<Mutex<bool>> = LazyLock::new(|| Mutex::new(false));

impl StreamProofPlugin {
    pub fn is_active() -> bool {
        *STREAM_PROOF_ACTIVE.lock()
    }

    pub fn set_active(active: bool) -> bool {
        let mut guard = STREAM_PROOF_ACTIVE.lock();
        *guard = active;
        *guard
    }

    pub fn toggle() -> bool {
        let mut guard = STREAM_PROOF_ACTIVE.lock();
        *guard = !*guard;
        *guard
    }

    pub fn auto_enable_with_stream(cfg: &DarkcordConfig) -> bool {
        cfg.get_bool("streamProof", "autoEnableWithStream", false)
    }

    pub fn handle_stream_change(is_streaming: bool, cfg: &DarkcordConfig) -> bool {
        if !cfg.is_enabled("streamProof") || !Self::auto_enable_with_stream(cfg) {
            return Self::is_active();
        }
        Self::set_active(is_streaming)
    }

    pub fn exclude_from_capture(is_streaming: bool, cfg: &DarkcordConfig) -> bool {
        if !cfg.is_enabled("streamProof") {
            return false;
        }
        Self::is_active()
            || (is_streaming && Self::auto_enable_with_stream(cfg))
            || cfg.get_bool("streamProof", "alwaysExclude", false)
    }
}

impl DarkcordPlugin for StreamProofPlugin {
    fn id(&self) -> &'static str { "streamProof" }
    fn name(&self) -> &'static str { "StreamProof" }
    fn description(&self) -> &'static str { "Hides messages, links, images, and DMs while streaming or toggled manually." }
}

// ---------------------------------------------------------------------------
// 12. translate
// ---------------------------------------------------------------------------
pub struct TranslatePlugin;

impl TranslatePlugin {
    pub fn build_translate_url(text: &str, target_lang: &str, engine: &str) -> String {
        let encoded = text
            .replace('%', "%25")
            .replace(' ', "%20")
            .replace('&', "%26")
            .replace('?', "%3F");
        match engine.to_ascii_lowercase().as_str() {
            "deepl" => format!("https://www.deepl.com/translator#auto/{target_lang}/{encoded}"),
            _ => format!("https://translate.google.com/?sl=auto&tl={target_lang}&text={encoded}&op=translate"),
        }
    }
}

impl DarkcordPlugin for TranslatePlugin {
    fn id(&self) -> &'static str { "translate" }
    fn name(&self) -> &'static str { "Translate" }
    fn description(&self) -> &'static str { "Builds Google Translate or DeepL links for message translation." }
}

// ---------------------------------------------------------------------------
// 13. unlimitedAccounts
// ---------------------------------------------------------------------------
pub struct UnlimitedAccountsPlugin;

impl UnlimitedAccountsPlugin {
    /// Returns maximum accounts allowed (`0` means unlimited).
    pub fn max_accounts(cfg: &DarkcordConfig) -> u64 {
        cfg.get_value("unlimitedAccounts", "maxAccounts")
            .and_then(|v| v.as_u64())
            .unwrap_or(0)
    }
}

impl DarkcordPlugin for UnlimitedAccountsPlugin {
    fn id(&self) -> &'static str { "unlimitedAccounts" }
    fn name(&self) -> &'static str { "UnlimitedAccounts" }
    fn description(&self) -> &'static str { "Removes the built-in account switcher limit (0 = unlimited)." }
}

// ---------------------------------------------------------------------------
// 14. unlockEmoji
// ---------------------------------------------------------------------------
pub struct UnlockEmojiPlugin;

impl UnlockEmojiPlugin {
    pub fn fallback_emoji_url(emoji_id: u64, animated: bool, size: u32) -> String {
        let ext = if animated { "gif" } else { "webp" };
        let sz = size.clamp(16, 128);
        format!("https://cdn.discordapp.com/emojis/{emoji_id}.{ext}?size={sz}")
    }
}

impl DarkcordPlugin for UnlockEmojiPlugin {
    fn id(&self) -> &'static str { "unlockEmoji" }
    fn name(&self) -> &'static str { "UnlockEmoji" }
    fn description(&self) -> &'static str { "Formats custom emoji CDN links as a fallback without Nitro." }
}

// ---------------------------------------------------------------------------
// 15. voiceDictation
// ---------------------------------------------------------------------------
pub struct VoiceDictationPlugin;

impl VoiceDictationPlugin {
    pub fn language(cfg: &DarkcordConfig) -> String {
        cfg.get_str("voiceDictation", "language", "auto")
    }
}

impl DarkcordPlugin for VoiceDictationPlugin {
    fn id(&self) -> &'static str { "voiceDictation" }
    fn name(&self) -> &'static str { "VoiceDictation" }
    fn description(&self) -> &'static str { "Configures transcription language for voice dictation." }
}

// ---------------------------------------------------------------------------
// 16. voiceMessages
// ---------------------------------------------------------------------------
pub struct VoiceMessagesPlugin;

impl VoiceMessagesPlugin {
    pub fn noise_suppression(cfg: &DarkcordConfig) -> bool {
        cfg.get_bool("voiceMessages", "noiseSuppression", true)
    }
}

impl DarkcordPlugin for VoiceMessagesPlugin {
    fn id(&self) -> &'static str { "voiceMessages" }
    fn name(&self) -> &'static str { "VoiceMessages" }
    fn description(&self) -> &'static str { "Configures voice message recording options including noise suppression." }
}

// ---------------------------------------------------------------------------
// 17. accountPanelServerProfile
// ---------------------------------------------------------------------------
pub struct AccountPanelServerProfilePlugin;

impl AccountPanelServerProfilePlugin {
    pub fn prioritize_server_profile(cfg: &DarkcordConfig) -> bool {
        cfg.is_enabled("accountPanelServerProfile")
    }
}

impl DarkcordPlugin for AccountPanelServerProfilePlugin {
    fn id(&self) -> &'static str { "accountPanelServerProfile" }
    fn name(&self) -> &'static str { "AccountPanelServerProfile" }
    fn description(&self) -> &'static str { "Prioritizes Server Profile when clicking your account panel." }
}

// ---------------------------------------------------------------------------
// 18. addAttachments
// ---------------------------------------------------------------------------
pub struct AddAttachmentsPlugin;

impl AddAttachmentsPlugin {
    pub fn can_attach_on_edit(cfg: &DarkcordConfig) -> bool {
        cfg.is_enabled("addAttachments")
    }
}

impl DarkcordPlugin for AddAttachmentsPlugin {
    fn id(&self) -> &'static str { "addAttachments" }
    fn name(&self) -> &'static str { "AddAttachments" }
    fn description(&self) -> &'static str { "Enables attaching new files while editing existing messages." }
}

// ---------------------------------------------------------------------------
// 19. advancedPermissions
// ---------------------------------------------------------------------------
pub struct AdvancedPermissionsPlugin;

impl AdvancedPermissionsPlugin {
    pub fn decode_bitmask(bits: u64) -> Vec<&'static str> {
        const TABLE: &[(u64, &str)] = &[
            (1 << 0, "CREATE_INSTANT_INVITE"),
            (1 << 1, "KICK_MEMBERS"),
            (1 << 2, "BAN_MEMBERS"),
            (1 << 3, "ADMINISTRATOR"),
            (1 << 4, "MANAGE_CHANNELS"),
            (1 << 5, "MANAGE_GUILD"),
            (1 << 10, "VIEW_CHANNEL"),
            (1 << 11, "SEND_MESSAGES"),
            (1 << 13, "MANAGE_MESSAGES"),
            (1 << 28, "MANAGE_ROLES"),
        ];
        TABLE
            .iter()
            .filter(|(flag, _)| bits & *flag != 0)
            .map(|(_, name)| *name)
            .collect()
    }
}

impl DarkcordPlugin for AdvancedPermissionsPlugin {
    fn id(&self) -> &'static str { "advancedPermissions" }
    fn name(&self) -> &'static str { "AdvancedPermissions" }
    fn description(&self) -> &'static str { "Decodes Discord permission bitmasks into readable permission names." }
}

// ---------------------------------------------------------------------------
// 20. altKrispSwitch
// ---------------------------------------------------------------------------
pub struct AltKrispSwitchPlugin;

impl AltKrispSwitchPlugin {
    pub fn next_mode(current: &str) -> &'static str {
        if current.eq_ignore_ascii_case("krisp") { "none" } else { "krisp" }
    }
}

impl DarkcordPlugin for AltKrispSwitchPlugin {
    fn id(&self) -> &'static str { "altKrispSwitch" }
    fn name(&self) -> &'static str { "AltKrispSwitch" }
    fn description(&self) -> &'static str { "Switches noise suppression directly between None and Krisp." }
}

// ---------------------------------------------------------------------------
// 21. alwaysAnimate
// ---------------------------------------------------------------------------
pub struct AlwaysAnimatePlugin;

impl AlwaysAnimatePlugin {
    pub fn animated_asset_url(url: &str, is_animated: bool) -> String {
        if !is_animated {
            return url.to_string();
        }
        url.replace(".webp", ".gif").replace(".png", ".gif")
    }
}

impl DarkcordPlugin for AlwaysAnimatePlugin {
    fn id(&self) -> &'static str { "alwaysAnimate" }
    fn name(&self) -> &'static str { "AlwaysAnimate" }
    fn description(&self) -> &'static str { "Always animates avatars, server icons, and decorations." }
}

// ---------------------------------------------------------------------------
// 22. alwaysExpandProfiles
// ---------------------------------------------------------------------------
pub struct AlwaysExpandProfilesPlugin;

impl AlwaysExpandProfilesPlugin {
    pub fn expand_to_modal(cfg: &DarkcordConfig) -> bool {
        cfg.is_enabled("alwaysExpandProfiles")
    }
}

impl DarkcordPlugin for AlwaysExpandProfilesPlugin {
    fn id(&self) -> &'static str { "alwaysExpandProfiles" }
    fn name(&self) -> &'static str { "AlwaysExpandProfiles" }
    fn description(&self) -> &'static str { "Always expands profile popouts to the full profile modal." }
}

// ---------------------------------------------------------------------------
// 23. alwaysExpandRoles
// ---------------------------------------------------------------------------
pub struct AlwaysExpandRolesPlugin;

impl AlwaysExpandRolesPlugin {
    pub fn hide_arrow(cfg: &DarkcordConfig) -> bool {
        cfg.get_bool("alwaysExpandRoles", "hideArrow", false)
    }
}

impl DarkcordPlugin for AlwaysExpandRolesPlugin {
    fn id(&self) -> &'static str { "alwaysExpandRoles" }
    fn name(&self) -> &'static str { "AlwaysExpandRoles" }
    fn description(&self) -> &'static str { "Expands role lists on profiles automatically." }
}

// ---------------------------------------------------------------------------
// 24. arRPC.web
// ---------------------------------------------------------------------------
pub struct ArRpcWebPlugin;

impl ArRpcWebPlugin {
    pub fn endpoint_url(port: u16) -> String {
        format!("ws://127.0.0.1:{port}")
    }
}

impl DarkcordPlugin for ArRpcWebPlugin {
    fn id(&self) -> &'static str { "arRPC.web" }
    fn name(&self) -> &'static str { "ArRPC" }
    fn description(&self) -> &'static str { "Formats local arRPC WebSocket bridge endpoint URLs." }
}

// ---------------------------------------------------------------------------
// 25. autoJumpToMessage
// ---------------------------------------------------------------------------
pub struct AutoJumpToMessagePlugin;

impl AutoJumpToMessagePlugin {
    pub fn should_jump(has_unread: bool, cfg: &DarkcordConfig) -> bool {
        cfg.is_enabled("autoJumpToMessage") && has_unread
    }
}

impl DarkcordPlugin for AutoJumpToMessagePlugin {
    fn id(&self) -> &'static str { "autoJumpToMessage" }
    fn name(&self) -> &'static str { "AutoJumpToMessage" }
    fn description(&self) -> &'static str { "Automatically jumps to the newest unread message in a channel." }
}

// ---------------------------------------------------------------------------
// 26. betterBackreading
// ---------------------------------------------------------------------------
pub struct BetterBackreadingPlugin;

impl BetterBackreadingPlugin {
    pub fn preload_px(cfg: &DarkcordConfig) -> u32 {
        cfg.get_value("betterBackreading", "preloadDistance")
            .and_then(|v| v.as_u64())
            .map(|n| (n as u32).clamp(300, 3000))
            .unwrap_or(1200)
    }
}

impl DarkcordPlugin for BetterBackreadingPlugin {
    fn id(&self) -> &'static str { "betterBackreading" }
    fn name(&self) -> &'static str { "BetterBackreading" }
    fn description(&self) -> &'static str { "Preloads images ahead of scroll position (300-3000 px)." }
}

// ---------------------------------------------------------------------------
// 27. betterForwards
// ---------------------------------------------------------------------------
pub struct BetterForwardsPlugin;

impl BetterForwardsPlugin {
    pub fn should_retry(attempt: u32, max_attempts: u32) -> bool {
        attempt < max_attempts
    }
}

impl DarkcordPlugin for BetterForwardsPlugin {
    fn id(&self) -> &'static str { "betterForwards" }
    fn name(&self) -> &'static str { "BetterForwards" }
    fn description(&self) -> &'static str { "Controls retry logic when forwarding messages fails." }
}

// ---------------------------------------------------------------------------
// 28. betterGifPicker
// ---------------------------------------------------------------------------
pub struct BetterGifPickerPlugin;

impl BetterGifPickerPlugin {
    pub fn keep_open(cfg: &DarkcordConfig) -> bool {
        cfg.is_enabled("betterGifPicker")
    }
}

impl DarkcordPlugin for BetterGifPickerPlugin {
    fn id(&self) -> &'static str { "betterGifPicker" }
    fn name(&self) -> &'static str { "BetterGifPicker" }
    fn description(&self) -> &'static str { "Keeps the GIF picker open after selecting a GIF." }
}

// ---------------------------------------------------------------------------
// 29. betterImageEditor
// ---------------------------------------------------------------------------
pub struct BetterImageEditorPlugin;

impl BetterImageEditorPlugin {
    pub fn shelf_limit(cfg: &DarkcordConfig) -> usize {
        cfg.get_value("betterImageEditor", "shelfLimit")
            .and_then(|v| v.as_u64())
            .map(|n| (n as usize).clamp(1, 50))
            .unwrap_or(10)
    }
}

impl DarkcordPlugin for BetterImageEditorPlugin {
    fn id(&self) -> &'static str { "betterImageEditor" }
    fn name(&self) -> &'static str { "BetterImageEditor" }
    fn description(&self) -> &'static str { "Configures shelf item capacity for the image editor." }
}

// ---------------------------------------------------------------------------
// 30. betterMutualServers
// ---------------------------------------------------------------------------
pub struct BetterMutualServersPlugin;

impl BetterMutualServersPlugin {
    pub fn summarize(guild_name: &str, role_count: usize, joined_date: &str) -> String {
        format!("{guild_name} — {role_count} roles • joined {joined_date}")
    }
}

impl DarkcordPlugin for BetterMutualServersPlugin {
    fn id(&self) -> &'static str { "betterMutualServers" }
    fn name(&self) -> &'static str { "BetterMutualServers" }
    fn description(&self) -> &'static str { "Shows role counts and join dates in mutual server lists." }
}

// ---------------------------------------------------------------------------
// 31. betterPlusReacts
// ---------------------------------------------------------------------------
pub struct BetterPlusReactsPlugin;

impl BetterPlusReactsPlugin {
    /// Parses `++:emoji:` into `(offset, ":emoji:")`.
    pub fn parse_plus_react(input: &str) -> Option<(usize, &str)> {
        let trimmed = input.trim();
        let pluses = trimmed.bytes().take_while(|&b| b == b'+').count();
        if pluses == 0 {
            return None;
        }
        let rest = trimmed[pluses..].trim();
        if rest.is_empty() {
            return None;
        }
        Some((pluses, rest))
    }
}

impl DarkcordPlugin for BetterPlusReactsPlugin {
    fn id(&self) -> &'static str { "betterPlusReacts" }
    fn name(&self) -> &'static str { "BetterPlusReacts" }
    fn description(&self) -> &'static str { "Parses leading + counts to react to earlier messages with an emoji." }
}

// ---------------------------------------------------------------------------
// 32. betterPollDetails
// ---------------------------------------------------------------------------
pub struct BetterPollDetailsPlugin;

impl BetterPollDetailsPlugin {
    pub fn percentages(counts: &[u64]) -> Vec<f32> {
        let total: u64 = counts.iter().sum();
        if total == 0 {
            return vec![0.0; counts.len()];
        }
        counts.iter().map(|&c| (c as f32 * 100.0) / total as f32).collect()
    }
}

impl DarkcordPlugin for BetterPollDetailsPlugin {
    fn id(&self) -> &'static str { "betterPollDetails" }
    fn name(&self) -> &'static str { "BetterPollDetails" }
    fn description(&self) -> &'static str { "Computes exact poll vote percentages from option counts." }
}

// ---------------------------------------------------------------------------
// 33. betterRoleDot
// ---------------------------------------------------------------------------
pub struct BetterRoleDotPlugin;

impl BetterRoleDotPlugin {
    pub fn both_styles(cfg: &DarkcordConfig) -> bool {
        cfg.get_bool("betterRoleDot", "bothStyles", true)
    }
}

impl DarkcordPlugin for BetterRoleDotPlugin {
    fn id(&self) -> &'static str { "betterRoleDot" }
    fn name(&self) -> &'static str { "BetterRoleDot" }
    fn description(&self) -> &'static str { "Shows both role dots and colored usernames simultaneously." }
}

// ---------------------------------------------------------------------------
// 34. betterSearch
// ---------------------------------------------------------------------------
pub struct BetterSearchPlugin;

impl BetterSearchPlugin {
    pub fn build_query(text: &str, from: Option<&str>, in_ch: Option<&str>, has: Option<&str>) -> String {
        let mut parts = Vec::new();
        if let Some(f) = from { parts.push(format!("from:{f}")); }
        if let Some(c) = in_ch { parts.push(format!("in:{c}")); }
        if let Some(h) = has { parts.push(format!("has:{h}")); }
        if !text.trim().is_empty() { parts.push(text.trim().to_string()); }
        parts.join(" ")
    }
}

impl DarkcordPlugin for BetterSearchPlugin {
    fn id(&self) -> &'static str { "betterSearch" }
    fn name(&self) -> &'static str { "BetterSearch" }
    fn description(&self) -> &'static str { "Builds structured channel search queries with from/in/has filters." }
}

// ---------------------------------------------------------------------------
// 35. betterSessions
// ---------------------------------------------------------------------------
pub struct BetterSessionsPlugin;

static KNOWN_SESSIONS: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(|| Mutex::new(HashSet::new()));

impl BetterSessionsPlugin {
    /// Returns `true` if `session_id` has not been seen before.
    pub fn register_session(session_id: &str) -> bool {
        KNOWN_SESSIONS.lock().insert(session_id.to_string())
    }
}

impl DarkcordPlugin for BetterSessionsPlugin {
    fn id(&self) -> &'static str { "betterSessions" }
    fn name(&self) -> &'static str { "BetterSessions" }
    fn description(&self) -> &'static str { "Tracks known client session IDs to spot new logins." }
}

// ---------------------------------------------------------------------------
// 36. betterUploadButton
// ---------------------------------------------------------------------------
pub struct BetterUploadButtonPlugin;

impl BetterUploadButtonPlugin {
    pub fn single_click_upload(cfg: &DarkcordConfig) -> bool {
        cfg.is_enabled("betterUploadButton")
    }
}

impl DarkcordPlugin for BetterUploadButtonPlugin {
    fn id(&self) -> &'static str { "betterUploadButton" }
    fn name(&self) -> &'static str { "BetterUploadButton" }
    fn description(&self) -> &'static str { "Opens the file picker on single click and menu on right click." }
}

pub fn wave2_batch3_plugins() -> Vec<Box<dyn DarkcordPlugin>> {
    vec![
        Box::new(ChannelWallpaperPlugin),
        Box::new(CursorMacOsPlugin),
        Box::new(GifConvertorPlugin),
        Box::new(MessageCleanerPlugin),
        Box::new(NoUnblockToJumpPlugin),
        Box::new(OverlayFixPlugin),
        Box::new(ServerBadgesPlugin),
        Box::new(ShowHiddenThingsPlugin),
        Box::new(SilentCallPlugin),
        Box::new(SpotifyCrackPlugin),
        Box::new(StreamProofPlugin),
        Box::new(TranslatePlugin),
        Box::new(UnlimitedAccountsPlugin),
        Box::new(UnlockEmojiPlugin),
        Box::new(VoiceDictationPlugin),
        Box::new(VoiceMessagesPlugin),
        Box::new(AccountPanelServerProfilePlugin),
        Box::new(AddAttachmentsPlugin),
        Box::new(AdvancedPermissionsPlugin),
        Box::new(AltKrispSwitchPlugin),
        Box::new(AlwaysAnimatePlugin),
        Box::new(AlwaysExpandProfilesPlugin),
        Box::new(AlwaysExpandRolesPlugin),
        Box::new(ArRpcWebPlugin),
        Box::new(AutoJumpToMessagePlugin),
        Box::new(BetterBackreadingPlugin),
        Box::new(BetterForwardsPlugin),
        Box::new(BetterGifPickerPlugin),
        Box::new(BetterImageEditorPlugin),
        Box::new(BetterMutualServersPlugin),
        Box::new(BetterPlusReactsPlugin),
        Box::new(BetterPollDetailsPlugin),
        Box::new(BetterRoleDotPlugin),
        Box::new(BetterSearchPlugin),
        Box::new(BetterSessionsPlugin),
        Box::new(BetterUploadButtonPlugin),
    ]
}
