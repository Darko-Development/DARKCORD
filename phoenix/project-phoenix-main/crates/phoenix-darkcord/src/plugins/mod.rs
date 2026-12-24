pub mod wave2;
pub mod wave2_logic;
pub mod wave2_batch2;
pub mod wave2_batch3;
pub mod wave2_batch4;
pub mod wave2_batch5;
pub mod wave2_batch6;
pub mod hooks;
pub mod darko;
pub mod extra;
pub mod parity_plugins;
pub mod std_parity_plugins;

use std::collections::BTreeSet;
use std::sync::LazyLock;

use parking_lot::Mutex;
use regex::Regex;
use serde_json::Value;

use crate::config::DarkcordConfig;
use crate::{DarkcordPlugin, PluginNotification};

const TRACKING_PARAMS: &[&str] = &[
    "utm_source",
    "utm_medium",
    "utm_campaign",
    "utm_term",
    "utm_content",
    "utm_id",
    "fbclid",
    "gclid",
    "dclid",
    "msclkid",
    "igshid",
    "igsh",
    "si",
    "mc_cid",
    "mc_eid",
    "_hsenc",
    "_hsmi",
    "mkt_tok",
    "vero_id",
    "ref_src",
    "ref_url",
    "spm",
    "feature",
];

static URL_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"https?://[^\s<>]+").expect("valid URL regex"));

static CODEBLOCK_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)```[^
]*
.*?```").expect("valid codeblock regex"));

static MULTI_SPACE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[ 	]{2,}").expect("valid space regex"));

static RELATIONSHIP_STATE: LazyLock<Mutex<RelationshipSnapshot>> =
    LazyLock::new(|| Mutex::new(RelationshipSnapshot::default()));

static VOICE_STATE: LazyLock<Mutex<std::collections::BTreeMap<u64, u64>>> =
    LazyLock::new(|| Mutex::new(std::collections::BTreeMap::new()));

#[derive(Default)]
struct RelationshipSnapshot {
    friends: BTreeSet<u64>,
    guilds: BTreeSet<u64>,
    group_dms: BTreeSet<u64>,
    initialized: bool,
}

fn clean_url(url: &str) -> String {
    let (base_and_query, fragment) = match url.split_once('#') {
        Some((before, frag)) => (before, Some(frag)),
        None => (url, None),
    };
    let Some((base, query)) = base_and_query.split_once('?') else {
        return url.to_string();
    };
    let kept: Vec<&str> = query
        .split('&')
        .filter(|pair| {
            let key = pair.split('=').next().unwrap_or("").to_ascii_lowercase();
            !key.is_empty() && !TRACKING_PARAMS.contains(&key.as_str())
        })
        .collect();
    let mut out = if kept.is_empty() {
        base.to_string()
    } else {
        format!("{base}?{}", kept.join("&"))
    };
    if let Some(frag) = fragment {
        out.push('#');
        out.push_str(frag);
    }
    out
}

pub struct ClearUrlsPlugin;
impl DarkcordPlugin for ClearUrlsPlugin {
    fn id(&self) -> &'static str { "clearURLs" }
    fn name(&self) -> &'static str { "ClearURLs" }
    fn description(&self) -> &'static str { "Automatically removes tracking parameters from URLs you send or edit." }
    fn on_before_send(&self, _channel: u64, content: String, _cfg: &DarkcordConfig) -> String {
        URL_RE.replace_all(&content, |c: &regex::Captures<'_>| clean_url(&c[0])).into_owned()
    }
    fn on_before_edit(&self, channel: u64, _msg: u64, content: String, cfg: &DarkcordConfig) -> String {
        self.on_before_send(channel, content, cfg)
    }
}

pub struct SilentTypingPlugin;
impl DarkcordPlugin for SilentTypingPlugin {
    fn id(&self) -> &'static str { "silentTyping" }
    fn name(&self) -> &'static str { "SilentTyping" }
    fn description(&self) -> &'static str { "Suppresses your outbound typing indicator globally." }
    fn suppress_typing(&self, _cfg: &DarkcordConfig) -> bool { true }
}

pub struct SilentMessageTogglePlugin;
impl DarkcordPlugin for SilentMessageTogglePlugin {
    fn id(&self) -> &'static str { "silentMessageToggle" }
    fn name(&self) -> &'static str { "SilentMessageToggle" }
    fn description(&self) -> &'static str { "Prefixes outbound messages with @silent to suppress push notifications." }
    fn on_before_send(&self, _channel: u64, content: String, _cfg: &DarkcordConfig) -> String {
        if content.starts_with("@silent ") {
            content
        } else {
            format!("@silent {content}")
        }
    }
}

pub struct TalkInReversePlugin;
impl DarkcordPlugin for TalkInReversePlugin {
    fn id(&self) -> &'static str { "talkInReverse" }
    fn name(&self) -> &'static str { "TalkInReverse" }
    fn description(&self) -> &'static str { "Reverses message content before sending." }
    fn on_before_send(&self, _channel: u64, content: String, _cfg: &DarkcordConfig) -> String {
        content.chars().rev().collect()
    }
}

pub struct WriteUpperCasePlugin;
impl DarkcordPlugin for WriteUpperCasePlugin {
    fn id(&self) -> &'static str { "writeUpperCase" }
    fn name(&self) -> &'static str { "WriteUpperCase" }
    fn description(&self) -> &'static str { "Capitalizes the start of messages and sentences (supports blockedWords)." }
    fn on_before_send(&self, _channel: u64, content: String, cfg: &DarkcordConfig) -> String {
        let blocked = cfg.get_string_list(self.id(), "blockedWords");
        let first_word = content.split_whitespace().next().unwrap_or("");
        if blocked.iter().any(|b| b.eq_ignore_ascii_case(first_word)) {
            return content;
        }
        let mut out = String::with_capacity(content.len());
        let mut cap_next = true;
        for ch in content.chars() {
            if cap_next && ch.is_alphabetic() {
                for up in ch.to_uppercase() {
                    out.push(up);
                }
                cap_next = false;
            } else {
                out.push(ch);
                if matches!(ch, '.' | '!' | '?' | '\n') {
                    cap_next = true;
                }
            }
        }
        out
    }
}

fn unindent_body(body: &str) -> String {
    let normalized = body.replace('\t', "    ");
    let min_indent = normalized
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.bytes().take_while(|b| *b == b' ').count())
        .min()
        .unwrap_or(0);
    if min_indent == 0 {
        return normalized;
    }
    normalized
        .lines()
        .map(|l| {
            if l.len() >= min_indent && l.as_bytes()[..min_indent].iter().all(|b| *b == b' ') {
                &l[min_indent..]
            } else {
                l
            }
        })
        .collect::<Vec<_>>()
        .join("
")
}

pub struct UnindentPlugin;
impl DarkcordPlugin for UnindentPlugin {
    fn id(&self) -> &'static str { "unindent" }
    fn name(&self) -> &'static str { "Unindent" }
    fn description(&self) -> &'static str { "Trims leading indentation from fenced code blocks." }
    fn on_before_send(&self, _channel: u64, content: String, _cfg: &DarkcordConfig) -> String {
        CODEBLOCK_RE
            .replace_all(&content, |c: &regex::Captures<'_>| {
                let block = &c[0];
                let Some(first_nl) = block.find('\n') else {
                    return block.to_string();
                };
                let Some(end_fence) = block.rfind("```") else {
                    return block.to_string();
                };
                if end_fence <= first_nl {
                    return block.to_string();
                }
                let header = &block[..first_nl];
                let body = &block[first_nl + 1..end_fence];
                let cleaned = unindent_body(body.trim_end_matches('\n'));
                format!("{header}
{cleaned}
```")
            })
            .into_owned()
    }
    fn on_before_edit(&self, channel: u64, _msg: u64, content: String, cfg: &DarkcordConfig) -> String {
        self.on_before_send(channel, content, cfg)
    }
}

pub struct SignaturePlugin;
impl DarkcordPlugin for SignaturePlugin {
    fn id(&self) -> &'static str { "signature" }
    fn name(&self) -> &'static str { "Signature" }
    fn description(&self) -> &'static str { "Appends a configurable text signature to outbound messages." }
    fn on_before_send(&self, _channel: u64, content: String, cfg: &DarkcordConfig) -> String {
        let sig = cfg.get_str(self.id(), "text", "");
        if sig.is_empty() || content.ends_with(&sig) {
            content
        } else {
            format!("{content}
{sig}")
        }
    }
}

pub struct SplitLargeMessagesPlugin;
impl DarkcordPlugin for SplitLargeMessagesPlugin {
    fn id(&self) -> &'static str { "splitLargeMessages" }
    fn name(&self) -> &'static str { "SplitLargeMessages" }
    fn description(&self) -> &'static str { "Splits outbound messages over Discord's 2000-character limit." }
    fn split_message(&self, content: &str, cfg: &DarkcordConfig) -> Vec<String> {
        let limit = cfg.get_usize(self.id(), "maxChars", 2000).clamp(100, 2000);
        if content.chars().count() <= limit {
            return vec![content.to_string()];
        }
        let mut chunks = Vec::new();
        let mut remaining = content;
        while !remaining.is_empty() {
            if remaining.chars().count() <= limit {
                chunks.push(remaining.to_string());
                break;
            }
            let byte_end = remaining
                .char_indices()
                .nth(limit)
                .map(|(i, _)| i)
                .unwrap_or(remaining.len());
            let slice = &remaining[..byte_end];
            let split_at = slice
                .rfind('\n')
                .or_else(|| slice.rfind(' '))
                .filter(|idx| *idx > 0)
                .unwrap_or(byte_end);
            chunks.push(remaining[..split_at].trim_end().to_string());
            remaining = remaining[split_at..].trim_start();
        }
        chunks
    }
}

pub struct GoogleThatPlugin;
impl DarkcordPlugin for GoogleThatPlugin {
    fn id(&self) -> &'static str { "googleThat" }
    fn name(&self) -> &'static str { "GoogleThat" }
    fn description(&self) -> &'static str { "Expands /googlethat <query> into a Google search link." }
    fn on_before_send(&self, _channel: u64, content: String, _cfg: &DarkcordConfig) -> String {
        if let Some(q) = content.strip_prefix("/googlethat ").map(str::trim)
            && !q.is_empty()
        {
            let encoded = q.replace(' ', "+");
            return format!("[{q}](https://www.google.com/search?q={encoded})");
        }
        content
    }
}

pub struct AtSomeonePlugin;
impl DarkcordPlugin for AtSomeonePlugin {
    fn id(&self) -> &'static str { "atSomeone" }
    fn name(&self) -> &'static str { "AtSomeone" }
    fn description(&self) -> &'static str { "Replaces @someone with a random member ID from configured candidates." }
    fn on_before_send(&self, channel: u64, content: String, cfg: &DarkcordConfig) -> String {
        if !content.contains("@someone") {
            return content;
        }
        let candidates = cfg.get_string_list(self.id(), "candidates");
        if candidates.is_empty() {
            return content;
        }
        let idx = (channel as usize + content.len()) % candidates.len();
        content.replace("@someone", &format!("<@{}>", candidates[idx]))
    }
}

pub struct CleanChannelNamePlugin;
impl DarkcordPlugin for CleanChannelNamePlugin {
    fn id(&self) -> &'static str { "cleanChannelName" }
    fn name(&self) -> &'static str { "CleanChannelName" }
    fn description(&self) -> &'static str { "Strips leading emoji and decorative separators from channel names." }
    fn transform_channel_name(&self, name: &str, _cfg: &DarkcordConfig) -> String {
        let trimmed = name.trim_start_matches(|c: char| !c.is_ascii_alphanumeric() && c != '#');
        if trimmed.is_empty() {
            name.to_string()
        } else {
            trimmed.to_string()
        }
    }
}

pub struct PolishWordingPlugin;
impl DarkcordPlugin for PolishWordingPlugin {
    fn id(&self) -> &'static str { "polishWording" }
    fn name(&self) -> &'static str { "PolishWording" }
    fn description(&self) -> &'static str { "Collapses duplicate spaces outside code blocks before sending." }
    fn on_before_send(&self, _channel: u64, content: String, _cfg: &DarkcordConfig) -> String {
        if content.contains("```") {
            return content;
        }
        MULTI_SPACE_RE.replace_all(content.trim(), " ").into_owned()
    }
}

pub struct RelationshipNotifierPlugin;
impl RelationshipNotifierPlugin {
    pub fn diff_snapshot(friends: BTreeSet<u64>, guilds: BTreeSet<u64>, group_dms: BTreeSet<u64>) -> Vec<PluginNotification> {
        let mut state = RELATIONSHIP_STATE.lock();
        let mut alerts = Vec::new();
        if state.initialized {
            for id in state.friends.difference(&friends) {
                alerts.push(PluginNotification {
                    plugin: "relationshipNotifier",
                    title: "Friend Removed".to_string(),
                    body: format!("User {id} is no longer in your friends list."),
                });
            }
            for id in state.guilds.difference(&guilds) {
                alerts.push(PluginNotification {
                    plugin: "relationshipNotifier",
                    title: "Server Removed".to_string(),
                    body: format!("You left or were removed from guild {id}."),
                });
            }
            for id in state.group_dms.difference(&group_dms) {
                alerts.push(PluginNotification {
                    plugin: "relationshipNotifier",
                    title: "Group DM Removed".to_string(),
                    body: format!("You left or were removed from group DM {id}."),
                });
            }
        }
        state.friends = friends;
        state.guilds = guilds;
        state.group_dms = group_dms;
        state.initialized = true;
        alerts
    }
}
impl DarkcordPlugin for RelationshipNotifierPlugin {
    fn id(&self) -> &'static str { "relationshipNotifier" }
    fn name(&self) -> &'static str { "RelationshipNotifier" }
    fn description(&self) -> &'static str { "Notifies you when a friend, server, or group DM removes you." }
}

pub struct MessageNotifierPlugin;
impl DarkcordPlugin for MessageNotifierPlugin {
    fn id(&self) -> &'static str { "messageNotifier" }
    fn name(&self) -> &'static str { "MessageNotifier" }
    fn description(&self) -> &'static str { "Emits notifications when watched user IDs send a message." }
    fn on_message_received(&self, channel: u64, author: u64, content: &str, cfg: &DarkcordConfig) -> Option<PluginNotification> {
        let watched = cfg.get_string_list(self.id(), "users");
        let author_str = author.to_string();
        if watched.iter().any(|id| id == &author_str) {
            Some(PluginNotification {
                plugin: self.id(),
                title: format!("Message from {author} in {channel}"),
                body: content.chars().take(120).collect(),
            })
        } else {
            None
        }
    }
}

pub struct PingNotificationsPlugin;
impl DarkcordPlugin for PingNotificationsPlugin {
    fn id(&self) -> &'static str { "pingNotifications" }
    fn name(&self) -> &'static str { "PingNotifications" }
    fn description(&self) -> &'static str { "Notifies when friends send messages in configured servers." }
    fn on_message_received(&self, channel: u64, author: u64, content: &str, cfg: &DarkcordConfig) -> Option<PluginNotification> {
        let friends = cfg.get_string_list(self.id(), "friends");
        let author_str = author.to_string();
        if friends.iter().any(|id| id == &author_str) {
            Some(PluginNotification {
                plugin: self.id(),
                title: format!("Friend {author} posted in {channel}"),
                body: content.chars().take(120).collect(),
            })
        } else {
            None
        }
    }
}

pub struct VoiceJoinMessagesPlugin;
impl VoiceJoinMessagesPlugin {
    pub fn record_transition(user_id: u64, new_channel: Option<u64>) -> Option<PluginNotification> {
        let mut map = VOICE_STATE.lock();
        let prev = match new_channel {
            Some(ch) => map.insert(user_id, ch),
            None => map.remove(&user_id),
        };
        if prev == new_channel {
            return None;
        }
        let body = match (prev, new_channel) {
            (None, Some(to)) => format!("User {user_id} joined voice channel {to}."),
            (Some(from), None) => format!("User {user_id} left voice channel {from}."),
            (Some(from), Some(to)) => format!("User {user_id} moved from {from} to {to}."),
            (None, None) => return None,
        };
        Some(PluginNotification {
            plugin: "voiceJoinMessages",
            title: "Voice Activity".to_string(),
            body,
        })
    }
}
impl DarkcordPlugin for VoiceJoinMessagesPlugin {
    fn id(&self) -> &'static str { "voiceJoinMessages" }
    fn name(&self) -> &'static str { "VoiceJoinMessages" }
    fn description(&self) -> &'static str { "Emits join, leave, and move notifications for voice channels." }
}

pub struct KeepCurrentChannelPlugin;
impl KeepCurrentChannelPlugin {
    pub fn remember(cfg: &mut DarkcordConfig, guild_id: Option<u64>, channel_id: u64) {
        if let Some(g) = guild_id {
            cfg.set_value("keepCurrentChannel", "lastGuildId", Value::String(g.to_string()));
        }
        cfg.set_value("keepCurrentChannel", "lastChannelId", Value::String(channel_id.to_string()));
    }
    pub fn recall(cfg: &DarkcordConfig) -> Option<(Option<u64>, u64)> {
        let ch = cfg.get_str("keepCurrentChannel", "lastChannelId", "").parse::<u64>().ok()?;
        let g = cfg.get_str("keepCurrentChannel", "lastGuildId", "").parse::<u64>().ok();
        Some((g, ch))
    }
}
impl DarkcordPlugin for KeepCurrentChannelPlugin {
    fn id(&self) -> &'static str { "keepCurrentChannel" }
    fn name(&self) -> &'static str { "KeepCurrentChannel" }
    fn description(&self) -> &'static str { "Persists and restores your last active guild and channel." }
}

pub struct NewGuildSettingsPlugin;
impl NewGuildSettingsPlugin {
    pub fn should_auto_mute(cfg: &DarkcordConfig) -> bool {
        cfg.get_bool("newGuildSettings", "muteGuild", true)
    }
}
impl DarkcordPlugin for NewGuildSettingsPlugin {
    fn id(&self) -> &'static str { "newGuildSettings" }
    fn name(&self) -> &'static str { "NewGuildSettings" }
    fn description(&self) -> &'static str { "Automatically mutes newly joined servers according to preferences." }
}

pub struct StreamerModeOnStreamPlugin;
impl StreamerModeOnStreamPlugin {
    pub fn streamer_mode_for(streaming: bool, cfg: &DarkcordConfig) -> bool {
        streaming && cfg.is_enabled("streamerModeOnStream")
    }
}
impl DarkcordPlugin for StreamerModeOnStreamPlugin {
    fn id(&self) -> &'static str { "streamerModeOnStream" }
    fn name(&self) -> &'static str { "StreamerModeOnStream" }
    fn description(&self) -> &'static str { "Signals Streamer Mode automatically while Go Live is active." }
}

pub struct StatusWhileActivePlugin;
impl StatusWhileActivePlugin {
    pub fn desired_status(in_voice: bool, cfg: &DarkcordConfig) -> Option<String> {
        if !in_voice || !cfg.is_enabled("statusWhileActive.desktop") {
            return None;
        }
        Some(cfg.get_str("statusWhileActive.desktop", "status", "dnd"))
    }
}
impl DarkcordPlugin for StatusWhileActivePlugin {
    fn id(&self) -> &'static str { "statusWhileActive.desktop" }
    fn name(&self) -> &'static str { "StatusWhileActive" }
    fn description(&self) -> &'static str { "Tracks voice activity and suggests a status override while in voice." }
}

pub fn builtin_plugins() -> Vec<Box<dyn DarkcordPlugin>> {
    let mut plugins: Vec<Box<dyn DarkcordPlugin>> = vec![
        Box::new(ClearUrlsPlugin),
        Box::new(SilentTypingPlugin),
        Box::new(SilentMessageTogglePlugin),
        Box::new(TalkInReversePlugin),
        Box::new(WriteUpperCasePlugin),
        Box::new(UnindentPlugin),
        Box::new(SignaturePlugin),
        Box::new(SplitLargeMessagesPlugin),
        Box::new(GoogleThatPlugin),
        Box::new(AtSomeonePlugin),
        Box::new(CleanChannelNamePlugin),
        Box::new(PolishWordingPlugin),
        Box::new(RelationshipNotifierPlugin),
        Box::new(MessageNotifierPlugin),
        Box::new(PingNotificationsPlugin),
        Box::new(VoiceJoinMessagesPlugin),
        Box::new(KeepCurrentChannelPlugin),
        Box::new(NewGuildSettingsPlugin),
        Box::new(StreamerModeOnStreamPlugin),
        Box::new(StatusWhileActivePlugin),
    ];
    plugins.extend(extra::extra_plugins());
    plugins.extend(darko::darko_plugins());
    plugins.extend(hooks::hook_plugins());
    plugins.extend(wave2_logic::wave2_logic_plugins());
    plugins.extend(wave2_batch2::wave2_batch2_plugins());
    plugins.extend(wave2_batch3::wave2_batch3_plugins());
    plugins.extend(wave2_batch4::wave2_batch4_plugins());
    plugins.extend(wave2_batch5::wave2_batch5_plugins());
    plugins.extend(wave2_batch6::wave2_batch6_plugins());
    plugins.extend(wave2::wave2_plugins());
    plugins.extend(parity_plugins::parity_plugins());
    plugins.extend(std_parity_plugins::std_parity_plugins());
    plugins
}
