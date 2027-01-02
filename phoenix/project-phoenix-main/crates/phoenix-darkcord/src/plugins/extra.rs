//! Native Rust implementations of the remaining 34 Tier-1 Darkcord plugins.
//! Together with `plugins::builtin_plugins()` (20 core plugins), all 54 Tier-1
//! logic/message/command/gateway plugins are implemented inside `phoenix-darkcord`.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use parking_lot::Mutex;
use regex::Regex;
use serde_json::Value;

use crate::config::DarkcordConfig;
use crate::{DarkcordPlugin, PluginNotification};

static LAST_ACTIVE: LazyLock<Mutex<BTreeMap<(u64, u64), u64>>> =
    LazyLock::new(|| Mutex::new(BTreeMap::new()));
static FAVORITE_GIFS: LazyLock<Mutex<BTreeSet<String>>> =
    LazyLock::new(|| Mutex::new(BTreeSet::new()));
static SUMMARIES: LazyLock<Mutex<BTreeMap<u64, Vec<String>>>> =
    LazyLock::new(|| Mutex::new(BTreeMap::new()));
static TIDAL_URL_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"https?://(?:www\.)?tidal\.com/(?:browse/)?(track|album|playlist)/([A-Za-z0-9-]+)").expect("valid tidal regex"));
static MSG_LINK_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"https?://(?:(?:ptb|canary)\.)?discord(?:app)?\.com/channels/(@me|\d+)/(\d+)/(\d+)").expect("valid msg link regex"));
static MUSIC_URL_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"https?://(?:open\.spotify\.com/(?:track|album)/[A-Za-z0-9]+|music\.apple\.com/[^\s]+)").expect("valid music regex"));

pub struct AnimalesePlugin;
impl AnimalesePlugin {
    pub fn volume(cfg: &DarkcordConfig) -> usize {
        cfg.get_usize("animalese", "volume", 50).min(100)
    }
    pub fn char_sequence(text: &str) -> Vec<char> {
        text.chars()
            .filter(|c| c.is_ascii_alphabetic())
            .map(|c| c.to_ascii_lowercase())
            .collect()
    }
}
impl DarkcordPlugin for AnimalesePlugin {
    fn id(&self) -> &'static str { "animalese" }
    fn name(&self) -> &'static str { "Animalese" }
    fn description(&self) -> &'static str { "Generates animalese sound token sequences for typed characters with configurable volume." }
}

pub struct AutoDndWhilePlayingPlugin;
impl AutoDndWhilePlayingPlugin {
    pub fn desired_status(game_running: bool, cfg: &DarkcordConfig) -> Option<String> {
        if game_running && cfg.is_enabled("autoDndWhilePlaying.discordDesktop") {
            Some(cfg.get_str("autoDndWhilePlaying.discordDesktop", "status", "dnd"))
        } else {
            None
        }
    }
}
impl DarkcordPlugin for AutoDndWhilePlayingPlugin {
    fn id(&self) -> &'static str { "autoDndWhilePlaying.discordDesktop" }
    fn name(&self) -> &'static str { "AutoDndWhilePlaying" }
    fn description(&self) -> &'static str { "Automatically switches status (default dnd) while a detected game is running." }
}

pub struct BetterCommandsPlugin;
impl BetterCommandsPlugin {
    pub fn auto_fill_optional_args(cfg: &DarkcordConfig) -> bool {
        cfg.get_bool("betterCommands", "autoFill", true)
    }
}
impl DarkcordPlugin for BetterCommandsPlugin {
    fn id(&self) -> &'static str { "betterCommands" }
    fn name(&self) -> &'static str { "BetterCommands" }
    fn description(&self) -> &'static str { "Fills slash commands with optional arguments automatically." }
}

pub struct BypassStatusPlugin;
impl BypassStatusPlugin {
    pub fn should_bypass(guild_id: u64, mentioned: bool, cfg: &DarkcordConfig) -> bool {
        if !mentioned || !cfg.is_enabled("bypassStatus") {
            return false;
        }
        let guilds = cfg.get_string_list("bypassStatus", "guilds");
        let gid = guild_id.to_string();
        guilds.iter().any(|g| g == &gid)
    }
}
impl DarkcordPlugin for BypassStatusPlugin {
    fn id(&self) -> &'static str { "bypassStatus" }
    fn name(&self) -> &'static str { "BypassStatus" }
    fn description(&self) -> &'static str { "Allows pings in selected guilds to bypass DND/status silencing." }
}

pub struct ClipUploadPlugin;
impl ClipUploadPlugin {
    pub fn is_supported_video_ext(path: &str) -> bool {
        let lower = path.to_ascii_lowercase();
        lower.ends_with(".mp4") || lower.ends_with(".mov") || lower.ends_with(".webm")
    }
}
impl DarkcordPlugin for ClipUploadPlugin {
    fn id(&self) -> &'static str { "clipUpload.desktop" }
    fn name(&self) -> &'static str { "ClipUpload" }
    fn description(&self) -> &'static str { "Validates and prepares local video files (.mp4/.mov/.webm) for clip upload." }
}

pub struct EquiTweaksPlugin;
impl EquiTweaksPlugin {
    pub fn mirror_camera(cfg: &DarkcordConfig) -> bool {
        cfg.get_bool("equiTweaks", "mirrorCamera", false)
    }
}
impl DarkcordPlugin for EquiTweaksPlugin {
    fn id(&self) -> &'static str { "equiTweaks" }
    fn name(&self) -> &'static str { "EquiTweaks" }
    fn description(&self) -> &'static str { "Quality-of-life tweaks including unmirrored local camera preview toggle." }
}

pub struct FastDeleteChannelsPlugin;
impl FastDeleteChannelsPlugin {
    pub fn toggle_key(cfg: &DarkcordConfig) -> String {
        cfg.get_str("fastDeleteChannels", "key", "Delete")
    }
}
impl DarkcordPlugin for FastDeleteChannelsPlugin {
    fn id(&self) -> &'static str { "fastDeleteChannels" }
    fn name(&self) -> &'static str { "FastDeleteChannels" }
    fn description(&self) -> &'static str { "Tracks hotkey configuration for quick channel deletion mode." }
}

pub struct FriendInvitesPlugin;
impl FriendInvitesPlugin {
    pub fn handle_command(content: &str) -> Option<&'static str> {
        match content.trim() {
            "/create friend invite" => Some("POST /users/@me/invites"),
            "/view friend invites" => Some("GET /users/@me/invites"),
            "/revoke friend invites" => Some("DELETE /users/@me/invites"),
            _ => None,
        }
    }
}
impl DarkcordPlugin for FriendInvitesPlugin {
    fn id(&self) -> &'static str { "friendInvites" }
    fn name(&self) -> &'static str { "FriendInvites" }
    fn description(&self) -> &'static str { "Maps friend invite slash commands to Discord REST endpoints." }
}

pub struct HopOnPlugin;
impl DarkcordPlugin for HopOnPlugin {
    fn id(&self) -> &'static str { "hopOn" }
    fn name(&self) -> &'static str { "HopOn" }
    fn description(&self) -> &'static str { "Matches incoming messages against a configurable regex trigger." }
    fn on_message_received(&self, channel: u64, author: u64, content: &str, cfg: &DarkcordConfig) -> Option<PluginNotification> {
        let pattern = cfg.get_str("hopOn", "regex", r"(?i)\bhop on\b");
        let re = Regex::new(&pattern).ok()?;
        if re.is_match(content) {
            Some(PluginNotification {
                plugin: self.id(),
                title: format!("HopOn trigger in {channel} from {author}"),
                body: content.chars().take(120).collect(),
            })
        } else {
            None
        }
    }
}

pub struct HuskPlugin;
impl DarkcordPlugin for HuskPlugin {
    fn id(&self) -> &'static str { "husk" }
    fn name(&self) -> &'static str { "Husk" }
    fn description(&self) -> &'static str { "Provides configurable emoji fallback settings for non-Nitro reactions." }
    fn on_before_send(&self, _channel: u64, content: String, cfg: &DarkcordConfig) -> String {
        let fallback = cfg.get_str("husk", "emoji", "");
        if !fallback.is_empty() && content.trim() == ":husk:" {
            fallback
        } else {
            content
        }
    }
}

pub struct IngtoninatorPlugin;
impl DarkcordPlugin for IngtoninatorPlugin {
    fn id(&self) -> &'static str { "ingtoninator" }
    fn name(&self) -> &'static str { "Ingtoninator" }
    fn description(&self) -> &'static str { "Appends 'ington' to the last word of outbound messages." }
    fn on_before_send(&self, _channel: u64, content: String, _cfg: &DarkcordConfig) -> String {
        let trimmed = content.trim_end();
        if trimmed.is_empty() || trimmed.ends_with("ington") {
            content
        } else {
            format!("{trimmed}ington")
        }
    }
}

pub struct InstantScreensharePlugin;
impl InstantScreensharePlugin {
    pub fn should_auto_share(in_voice: bool, cfg: &DarkcordConfig) -> bool {
        in_voice && cfg.is_enabled("instantScreenshare")
    }
}
impl DarkcordPlugin for InstantScreensharePlugin {
    fn id(&self) -> &'static str { "instantScreenshare" }
    fn name(&self) -> &'static str { "InstantScreenshare" }
    fn description(&self) -> &'static str { "Signals automatic Go Live screen share on joining a voice channel." }
}

pub struct InvisibleChatPlugin;
impl InvisibleChatPlugin {
    /// Lightweight XOR + hex envelope compatible with plugin-local secret keys.
    /// Not cryptographic encryption—intended for casual obfuscation in chat.
    pub fn encode_with_key(plaintext: &str, key: &str) -> String {
        let k = key.as_bytes();
        if k.is_empty() {
            return plaintext.to_string();
        }
        let mut out = String::from("inv:");
        for (i, b) in plaintext.bytes().enumerate() {
            let x = b ^ k[i % k.len()];
            out.push_str(&format!("{x:02x}"));
        }
        out
    }

    pub fn decode_with_key(encoded: &str, key: &str) -> Option<String> {
        let hex = encoded.strip_prefix("inv:")?;
        let k = key.as_bytes();
        if k.is_empty() || hex.len() % 2 != 0 {
            return None;
        }
        let mut bytes = Vec::with_capacity(hex.len() / 2);
        for i in (0..hex.len()).step_by(2) {
            let val = u8::from_str_radix(&hex[i..i + 2], 16).ok()?;
            bytes.push(val ^ k[(i / 2) % k.len()]);
        }
        String::from_utf8(bytes).ok()
    }
}
impl DarkcordPlugin for InvisibleChatPlugin {
    fn id(&self) -> &'static str { "invisibleChat.desktop" }
    fn name(&self) -> &'static str { "InvisibleChat" }
    fn description(&self) -> &'static str { "Encodes/decodes obfuscated chat payloads with configured shared keys." }
    fn on_before_send(&self, _channel: u64, content: String, cfg: &DarkcordConfig) -> String {
        let key = cfg.get_str(self.id(), "activePassword", "");
        if key.is_empty() {
            return content;
        }
        if let Some(secret) = content.strip_prefix("/encrypt ").map(str::trim) {
            Self::encode_with_key(secret, &key)
        } else {
            content
        }
    }
}

pub struct JumpToPlugin;
impl JumpToPlugin {
    pub fn jump_top_target() -> &'static str { "start" }
    pub fn jump_bottom_target() -> &'static str { "end" }
}
impl DarkcordPlugin for JumpToPlugin {
    fn id(&self) -> &'static str { "jumpTo" }
    fn name(&self) -> &'static str { "JumpTo" }
    fn description(&self) -> &'static str { "Provides jump-to-start and jump-to-bottom navigation helpers for channels and DMs." }
}

pub struct LastActivePlugin;
impl LastActivePlugin {
    pub fn record(channel_id: u64, user_id: u64, message_id: u64) {
        LAST_ACTIVE.lock().insert((channel_id, user_id), message_id);
    }
    pub fn recall(channel_id: u64, user_id: u64) -> Option<u64> {
        LAST_ACTIVE.lock().get(&(channel_id, user_id)).copied()
    }
}
impl DarkcordPlugin for LastActivePlugin {
    fn id(&self) -> &'static str { "lastActive" }
    fn name(&self) -> &'static str { "LastActive" }
    fn description(&self) -> &'static str { "Tracks each user's most recent message ID per channel for quick jumping." }
}

pub struct MessageLinkEmbedsPlugin;
impl MessageLinkEmbedsPlugin {
    pub fn extract_links(content: &str) -> Vec<(String, u64, u64)> {
        MSG_LINK_RE
            .captures_iter(content)
            .filter_map(|c| {
                let guild = c[1].to_string();
                let ch = c[2].parse::<u64>().ok()?;
                let msg = c[3].parse::<u64>().ok()?;
                Some((guild, ch, msg))
            })
            .collect()
    }
}
impl DarkcordPlugin for MessageLinkEmbedsPlugin {
    fn id(&self) -> &'static str { "messageLinkEmbeds" }
    fn name(&self) -> &'static str { "MessageLinkEmbeds" }
    fn description(&self) -> &'static str { "Parses Discord message links so Phoenix can preview referenced messages." }
}

pub struct OrbolayBridgePlugin;
impl OrbolayBridgePlugin {
    pub fn port(cfg: &DarkcordConfig) -> usize {
        cfg.get_usize("orbolayBridge", "port", 6888)
    }
}
impl DarkcordPlugin for OrbolayBridgePlugin {
    fn id(&self) -> &'static str { "orbolayBridge" }
    fn name(&self) -> &'static str { "OrbolayBridge" }
    fn description(&self) -> &'static str { "Holds Orbolay overlay bridge port and connection configuration." }
}

pub struct PauseInvitesForeverPlugin;
impl PauseInvitesForeverPlugin {
    /// Sentinel value used by Discord for indefinite invite pause.
    pub fn indefinite_expiry() -> &'static str {
        "9999-12-31T23:59:59+00:00"
    }
}
impl DarkcordPlugin for PauseInvitesForeverPlugin {
    fn id(&self) -> &'static str { "pauseInvitesForever" }
    fn name(&self) -> &'static str { "PauseInvitesForever" }
    fn description(&self) -> &'static str { "Provides indefinite invite-pause expiration metadata for guild moderation." }
}

pub struct RpcStatsPlugin;
impl RpcStatsPlugin {
    pub fn image_override(cfg: &DarkcordConfig) -> String {
        cfg.get_str("rpcStats", "image", "")
    }
}
impl DarkcordPlugin for RpcStatsPlugin {
    fn id(&self) -> &'static str { "rpcStats" }
    fn name(&self) -> &'static str { "RpcStats" }
    fn description(&self) -> &'static str { "Stores custom RPC stats image and display preferences." }
}

pub struct SaveFavoriteGifsPlugin;
impl SaveFavoriteGifsPlugin {
    pub fn add(url: &str) {
        FAVORITE_GIFS.lock().insert(url.to_string());
    }
    pub fn list() -> Vec<String> {
        FAVORITE_GIFS.lock().iter().cloned().collect()
    }
    pub fn export_json() -> Value {
        serde_json::json!(Self::list())
    }
}
impl DarkcordPlugin for SaveFavoriteGifsPlugin {
    fn id(&self) -> &'static str { "saveFavoriteGIFs" }
    fn name(&self) -> &'static str { "SaveFavoriteGIFs" }
    fn description(&self) -> &'static str { "Tracks and exports favorite GIF URLs as JSON." }
}

pub struct SeeSummariesPlugin;
impl SeeSummariesPlugin {
    pub fn push(channel_id: u64, summary: String) {
        let mut guard = SUMMARIES.lock();
        let entry = guard.entry(channel_id).or_default();
        entry.push(summary);
        if entry.len() > 50 {
            let overflow = entry.len() - 50;
            entry.drain(0..overflow);
        }
    }
    pub fn for_channel(channel_id: u64) -> Vec<String> {
        SUMMARIES.lock().get(&channel_id).cloned().unwrap_or_default()
    }
}
impl DarkcordPlugin for SeeSummariesPlugin {
    fn id(&self) -> &'static str { "seeSummaries" }
    fn name(&self) -> &'static str { "SeeSummaries" }
    fn description(&self) -> &'static str { "Caches up to 50 conversation summaries per channel." }
}

pub struct ShowMessageEmbedsPlugin;
impl ShowMessageEmbedsPlugin {
    pub fn strip_angle_brackets(content: &str) -> String {
        content
            .replace("<https://", "https://")
            .replace("<http://", "http://")
            .replace('>', "")
    }
}
impl DarkcordPlugin for ShowMessageEmbedsPlugin {
    fn id(&self) -> &'static str { "showMessageEmbeds" }
    fn name(&self) -> &'static str { "ShowMessageEmbeds" }
    fn description(&self) -> &'static str { "Helper to unsuppress angle-bracketed links so embeds can render." }
}

pub struct SongLinkPlugin;
impl SongLinkPlugin {
    pub fn convert_url(url: &str) -> Option<String> {
        if MUSIC_URL_RE.is_match(url) {
            Some(format!("https://song.link/{url}"))
        } else {
            None
        }
    }
}
impl DarkcordPlugin for SongLinkPlugin {
    fn id(&self) -> &'static str { "songLink.desktop" }
    fn name(&self) -> &'static str { "SongLink" }
    fn description(&self) -> &'static str { "Converts Spotify/Apple Music links into universal song.link URLs." }
    fn on_before_send(&self, _channel: u64, content: String, cfg: &DarkcordConfig) -> String {
        if !cfg.get_bool(self.id(), "autoReplace", false) {
            return content;
        }
        MUSIC_URL_RE
            .replace_all(&content, |c: &regex::Captures<'_>| format!("https://song.link/{}", &c[0]))
            .into_owned()
    }
}

pub struct SpotifyActivityTogglePlugin;
impl SpotifyActivityTogglePlugin {
    pub fn activity_hidden(cfg: &DarkcordConfig) -> bool {
        cfg.get_bool("spotifyActivityToggle", "hidden", false)
    }
}
impl DarkcordPlugin for SpotifyActivityTogglePlugin {
    fn id(&self) -> &'static str { "spotifyActivityToggle" }
    fn name(&self) -> &'static str { "SpotifyActivityToggle" }
    fn description(&self) -> &'static str { "Tracks Spotify activity visibility toggle state." }
}

pub struct SpotifyShareCommandsPlugin;
impl SpotifyShareCommandsPlugin {
    pub fn format_share(kind: &str, url: &str) -> String {
        format!("Current Spotify {kind}: {url}")
    }
}
impl DarkcordPlugin for SpotifyShareCommandsPlugin {
    fn id(&self) -> &'static str { "spotifyShareCommands" }
    fn name(&self) -> &'static str { "SpotifyShareCommands" }
    fn description(&self) -> &'static str { "Formats share commands for your active Spotify track, album, or artist." }
}

pub struct SteamStatusSyncPlugin;
impl SteamStatusSyncPlugin {
    pub fn mapped_status(discord_status: &str, cfg: &DarkcordConfig) -> String {
        match discord_status {
            "online" => cfg.get_str("steamStatusSync", "online", "Online"),
            "idle" => cfg.get_str("steamStatusSync", "idle", "Away"),
            "dnd" => cfg.get_str("steamStatusSync", "dnd", "DoNotDisturb"),
            _ => "Invisible".to_string(),
        }
    }
}
impl DarkcordPlugin for SteamStatusSyncPlugin {
    fn id(&self) -> &'static str { "steamStatusSync" }
    fn name(&self) -> &'static str { "SteamStatusSync" }
    fn description(&self) -> &'static str { "Maps Discord presence states to corresponding Steam status strings." }
}

pub struct TidalEmbedsPlugin;
impl DarkcordPlugin for TidalEmbedsPlugin {
    fn id(&self) -> &'static str { "tidalEmbeds" }
    fn name(&self) -> &'static str { "TidalEmbeds" }
    fn description(&self) -> &'static str { "Rewrites TIDAL URLs into embeddable player links." }
    fn on_before_send(&self, _channel: u64, content: String, _cfg: &DarkcordConfig) -> String {
        TIDAL_URL_RE
            .replace_all(&content, |c: &regex::Captures<'_>| {
                format!("https://embed.tidal.com/{}s/{}", &c[1], &c[2])
            })
            .into_owned()
    }
}

pub struct UnsuppressEmbedsPlugin;
impl UnsuppressEmbedsPlugin {
    pub fn unsuppress_flags(current_flags: u64) -> u64 {
        // Discord SUPPRESS_EMBEDS flag bit is 1 << 2
        current_flags & !(1 << 2)
    }
}
impl DarkcordPlugin for UnsuppressEmbedsPlugin {
    fn id(&self) -> &'static str { "unsuppressEmbeds" }
    fn name(&self) -> &'static str { "UnsuppressEmbeds" }
    fn description(&self) -> &'static str { "Clears the Discord SUPPRESS_EMBEDS message flag bit." }
}

pub struct ValidReplyPlugin;
impl ValidReplyPlugin {
    pub fn is_reply_reference_valid(message_id: Option<u64>) -> bool {
        message_id.is_some_and(|id| id > 0)
    }
}
impl DarkcordPlugin for ValidReplyPlugin {
    fn id(&self) -> &'static str { "validReply" }
    fn name(&self) -> &'static str { "ValidReply" }
    fn description(&self) -> &'static str { "Validates reply target references before rendering or submitting replies." }
}

pub struct VcNarratorPlugin;
impl VcNarratorPlugin {
    pub fn format_announcement(user: &str, action: &str, channel: &str) -> String {
        format!("{user} {action} {channel}")
    }
}
impl DarkcordPlugin for VcNarratorPlugin {
    fn id(&self) -> &'static str { "vcNarrator" }
    fn name(&self) -> &'static str { "VcNarrator" }
    fn description(&self) -> &'static str { "Formats voice channel join/leave/move announcements for TTS." }
}

pub struct VoiceChatUtilsPlugin;
impl VoiceChatUtilsPlugin {
    pub fn batch_limit(cfg: &DarkcordConfig) -> usize {
        cfg.get_usize("voiceChatUtils", "waitAfter", 5).max(1)
    }
    pub fn wait_seconds(cfg: &DarkcordConfig) -> usize {
        cfg.get_usize("voiceChatUtils", "waitSeconds", 2)
    }
}
impl DarkcordPlugin for VoiceChatUtilsPlugin {
    fn id(&self) -> &'static str { "voiceChatUtils" }
    fn name(&self) -> &'static str { "VoiceChatUtils" }
    fn description(&self) -> &'static str { "Provides rate-limit batching settings for bulk voice moderation actions." }
}

pub struct VoiceRejoinPlugin;
impl VoiceRejoinPlugin {
    pub fn rejoin_delay_secs(cfg: &DarkcordConfig) -> usize {
        cfg.get_usize("voiceRejoin", "delaySecs", 3)
    }
}
impl DarkcordPlugin for VoiceRejoinPlugin {
    fn id(&self) -> &'static str { "voiceRejoin" }
    fn name(&self) -> &'static str { "VoiceRejoin" }
    fn description(&self) -> &'static str { "Stores reconnect delay settings for automatic voice channel rejoin." }
}

pub struct WaitForSlotPlugin;
impl WaitForSlotPlugin {
    pub fn join_immediately(cfg: &DarkcordConfig) -> bool {
        cfg.get_bool("waitForSlot", "joinImmediately", true)
    }
}
impl DarkcordPlugin for WaitForSlotPlugin {
    fn id(&self) -> &'static str { "waitForSlot" }
    fn name(&self) -> &'static str { "WaitForSlot" }
    fn description(&self) -> &'static str { "Controls automatic retry/join behavior when a voice channel is full." }
}

pub struct XsOverlayPlugin;
impl XsOverlayPlugin {
    pub fn port(cfg: &DarkcordConfig) -> usize {
        cfg.get_usize("xsOverlay", "port", 42069)
    }
}
impl DarkcordPlugin for XsOverlayPlugin {
    fn id(&self) -> &'static str { "xsOverlay" }
    fn name(&self) -> &'static str { "XSOverlay" }
    fn description(&self) -> &'static str { "Stores XSOverlay WebSocket bridge port settings for VR notifications." }
}

pub fn extra_plugins() -> Vec<Box<dyn DarkcordPlugin>> {
    vec![
        Box::new(AnimalesePlugin),
        Box::new(AutoDndWhilePlayingPlugin),
        Box::new(BetterCommandsPlugin),
        Box::new(BypassStatusPlugin),
        Box::new(ClipUploadPlugin),
        Box::new(EquiTweaksPlugin),
        Box::new(FastDeleteChannelsPlugin),
        Box::new(FriendInvitesPlugin),
        Box::new(HopOnPlugin),
        Box::new(HuskPlugin),
        Box::new(IngtoninatorPlugin),
        Box::new(InstantScreensharePlugin),
        Box::new(InvisibleChatPlugin),
        Box::new(JumpToPlugin),
        Box::new(LastActivePlugin),
        Box::new(MessageLinkEmbedsPlugin),
        Box::new(OrbolayBridgePlugin),
        Box::new(PauseInvitesForeverPlugin),
        Box::new(RpcStatsPlugin),
        Box::new(SaveFavoriteGifsPlugin),
        Box::new(SeeSummariesPlugin),
        Box::new(ShowMessageEmbedsPlugin),
        Box::new(SongLinkPlugin),
        Box::new(SpotifyActivityTogglePlugin),
        Box::new(SpotifyShareCommandsPlugin),
        Box::new(SteamStatusSyncPlugin),
        Box::new(TidalEmbedsPlugin),
        Box::new(UnsuppressEmbedsPlugin),
        Box::new(ValidReplyPlugin),
        Box::new(VcNarratorPlugin),
        Box::new(VoiceChatUtilsPlugin),
        Box::new(VoiceRejoinPlugin),
        Box::new(WaitForSlotPlugin),
        Box::new(XsOverlayPlugin),
    ]
}
