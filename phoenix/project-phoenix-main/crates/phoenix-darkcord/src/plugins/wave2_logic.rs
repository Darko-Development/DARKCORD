//! Wave-2 Batch 1: 30 real Rust implementations promoted from `wave2.rs`
//! descriptor stubs into functional `DarkcordPlugin` implementations.
//!
//! Each plugin here exposes clean, testable Rust logic and hooks into
//! `on_before_send`, `on_before_edit`, `on_message_received`, or helper APIs.

use std::sync::LazyLock;

use regex::Regex;

use crate::{DarkcordConfig, DarkcordPlugin, PluginNotification};

// ---------------------------------------------------------------------------
// 1. baseDecoder
// ---------------------------------------------------------------------------
pub struct BaseDecoderPlugin;

impl BaseDecoderPlugin {
    /// Decodes a standard or URL-safe base64 string into UTF-8 text.
    pub fn decode_base64(input: &str) -> Option<String> {
        let clean: Vec<u8> = input
            .bytes()
            .filter(|b| !b.is_ascii_whitespace())
            .collect();
        if clean.is_empty() || clean.len() < 4 {
            return None;
        }
        let val = |b: u8| -> Option<u8> {
            match b {
                b'A'..=b'Z' => Some(b - b'A'),
                b'a'..=b'z' => Some(b - b'a' + 26),
                b'0'..=b'9' => Some(b - b'0' + 52),
                b'+' | b'-' => Some(62),
                b'/' | b'_' => Some(63),
                _ => None,
            }
        };
        let mut out = Vec::with_capacity((clean.len() * 3) / 4);
        let mut i = 0;
        while i < clean.len() {
            let b0 = clean[i];
            let b1 = *clean.get(i + 1)?;
            let b2 = *clean.get(i + 2).unwrap_or(&b'=');
            let b3 = *clean.get(i + 3).unwrap_or(&b'=');
            let v0 = val(b0)?;
            let v1 = val(b1)?;
            out.push((v0 << 2) | (v1 >> 4));
            if b2 != b'=' {
                let v2 = val(b2)?;
                out.push(((v1 & 0x0f) << 4) | (v2 >> 2));
                if b3 != b'=' {
                    let v3 = val(b3)?;
                    out.push(((v2 & 0x03) << 6) | v3);
                }
            }
            i += 4;
        }
        String::from_utf8(out).ok()
    }
}

impl DarkcordPlugin for BaseDecoderPlugin {
    fn id(&self) -> &'static str { "baseDecoder" }
    fn name(&self) -> &'static str { "BaseDecoder" }
    fn description(&self) -> &'static str { "Decodes base64 content inside messages into readable UTF-8 text." }

    fn on_message_received(
        &self,
        _channel: u64,
        author: u64,
        content: &str,
        _cfg: &DarkcordConfig,
    ) -> Option<PluginNotification> {
        let trimmed = content.trim();
        if trimmed.len() >= 12 && trimmed.len() % 4 == 0 && !trimmed.contains(' ') {
            if let Some(decoded) = Self::decode_base64(trimmed) {
                if decoded.chars().all(|c| !c.is_control() || c == '\n' || c == '\t') {
                    return Some(PluginNotification {
                        plugin: "baseDecoder",
                        title: format!("Decoded base64 from {author}"),
                        body: decoded,
                    });
                }
            }
        }
        None
    }
}

// ---------------------------------------------------------------------------
// 2. normalizeMessageLinks
// ---------------------------------------------------------------------------
pub struct NormalizeMessageLinksPlugin;

impl NormalizeMessageLinksPlugin {
    pub fn normalize(content: &str) -> String {
        content
            .replace("https://canary.discord.com/channels/", "https://discord.com/channels/")
            .replace("https://ptb.discord.com/channels/", "https://discord.com/channels/")
            .replace("https://canary.discordapp.com/channels/", "https://discord.com/channels/")
            .replace("https://ptb.discordapp.com/channels/", "https://discord.com/channels/")
    }
}

impl DarkcordPlugin for NormalizeMessageLinksPlugin {
    fn id(&self) -> &'static str { "normalizeMessageLinks" }
    fn name(&self) -> &'static str { "NormalizeMessageLinks" }
    fn description(&self) -> &'static str { "Strips canary/ptb prefixes from Discord message links." }

    fn on_before_send(&self, _channel: u64, content: String, _cfg: &DarkcordConfig) -> String {
        Self::normalize(&content)
    }

    fn on_before_edit(&self, _channel: u64, _msg: u64, content: String, _cfg: &DarkcordConfig) -> String {
        Self::normalize(&content)
    }
}

// ---------------------------------------------------------------------------
// 3. sendTimestamps
// ---------------------------------------------------------------------------
pub struct SendTimestampsPlugin;

impl SendTimestampsPlugin {
    pub fn format_discord_timestamp(unix_secs: i64, style: char) -> String {
        let valid = match style {
            't' | 'T' | 'd' | 'D' | 'f' | 'F' | 'R' => style,
            _ => 'f',
        };
        format!("<t:{unix_secs}:{valid}>")
    }
}

impl DarkcordPlugin for SendTimestampsPlugin {
    fn id(&self) -> &'static str { "sendTimestamps" }
    fn name(&self) -> &'static str { "SendTimestamps" }
    fn description(&self) -> &'static str { "Converts inline timestamps in outgoing messages to Discord timestamp tags." }

    fn on_before_send(&self, _channel: u64, content: String, cfg: &DarkcordConfig) -> String {
        static RE_UNIX: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"@ts:(\d{9,11})(?::([tTdDfFR]))?").unwrap());
        let default_style = cfg
            .get_str("sendTimestamps", "style", "f")
            .chars()
            .next()
            .unwrap_or('f');
        RE_UNIX
            .replace_all(&content, |caps: &regex::Captures<'_>| {
                let secs: i64 = caps[1].parse().unwrap_or(0);
                let style = caps
                    .get(2)
                    .and_then(|m| m.as_str().chars().next())
                    .unwrap_or(default_style);
                Self::format_discord_timestamp(secs, style)
            })
            .into_owned()
    }
}

// ---------------------------------------------------------------------------
// 4. dontRoundMyTimestamps
// ---------------------------------------------------------------------------
pub struct DontRoundMyTimestampsPlugin;

impl DontRoundMyTimestampsPlugin {
    /// Always floors relative durations (e.g. 7.6 years -> "7y").
    pub fn format_relative_floor(seconds: u64) -> String {
        const MIN: u64 = 60;
        const HOUR: u64 = 3600;
        const DAY: u64 = 86_400;
        const MONTH: u64 = 30 * DAY;
        const YEAR: u64 = 365 * DAY;

        if seconds >= YEAR {
            format!("{}y", seconds / YEAR)
        } else if seconds >= MONTH {
            format!("{}mo", seconds / MONTH)
        } else if seconds >= DAY {
            format!("{}d", seconds / DAY)
        } else if seconds >= HOUR {
            format!("{}h", seconds / HOUR)
        } else if seconds >= MIN {
            format!("{}m", seconds / MIN)
        } else {
            format!("{seconds}s")
        }
    }
}

impl DarkcordPlugin for DontRoundMyTimestampsPlugin {
    fn id(&self) -> &'static str { "dontRoundMyTimestamps" }
    fn name(&self) -> &'static str { "DontRoundMyTimestamps" }
    fn description(&self) -> &'static str { "Always rounds relative timestamps down instead of up." }
}

// ---------------------------------------------------------------------------
// 5. betterTimeMention
// ---------------------------------------------------------------------------
pub struct BetterTimeMentionPlugin;

impl BetterTimeMentionPlugin {
    /// Parses a relative duration like `24m`, `2h`, `2 hours`, `30s`, `3d`.
    pub fn parse_duration_secs(spec: &str) -> Option<i64> {
        static RE_DUR: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(?i)^(\d+)\s*(s|sec|secs|second|seconds|m|min|mins|minute|minutes|h|hr|hrs|hour|hours|d|day|days)$").unwrap());
        let caps = RE_DUR.captures(spec.trim())?;
        let n: i64 = caps[1].parse().ok()?;
        let unit = caps[2].to_ascii_lowercase();
        let mult = if unit.starts_with('s') {
            1
        } else if unit.starts_with('m') {
            60
        } else if unit.starts_with('h') {
            3600
        } else if unit.starts_with('d') {
            86_400
        } else {
            return None;
        };
        Some(n.saturating_mul(mult))
    }
}

impl DarkcordPlugin for BetterTimeMentionPlugin {
    fn id(&self) -> &'static str { "betterTimeMention" }
    fn name(&self) -> &'static str { "BetterTimeMention" }
    fn description(&self) -> &'static str { "Expands @time+<dur> mentions into Discord relative timestamp tags." }

    fn on_before_send(&self, _channel: u64, content: String, _cfg: &DarkcordConfig) -> String {
        static RE_AT_TIME: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(?i)@time\+(\d+(?:s|m|h|d))").unwrap());
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        RE_AT_TIME
            .replace_all(&content, |caps: &regex::Captures<'_>| {
                if let Some(delta) = Self::parse_duration_secs(&caps[1]) {
                    format!("<t:{}:R>", now.saturating_add(delta))
                } else {
                    caps[0].to_string()
                }
            })
            .into_owned()
    }
}

// ---------------------------------------------------------------------------
// 6. textReplace
// ---------------------------------------------------------------------------
pub struct TextReplacePlugin;

impl TextReplacePlugin {
    pub fn apply_rules(mut text: String, cfg: &DarkcordConfig) -> String {
        if let Some(serde_json::Value::Array(rules)) = cfg.get_value("textReplace", "rules") {
            for rule in rules {
                if let (Some(find), Some(repl)) = (
                    rule.get("find").and_then(|v| v.as_str()),
                    rule.get("replace").and_then(|v| v.as_str()),
                ) {
                    if !find.is_empty() {
                        text = text.replace(find, repl);
                    }
                }
            }
        }
        text
    }
}

impl DarkcordPlugin for TextReplacePlugin {
    fn id(&self) -> &'static str { "textReplace" }
    fn name(&self) -> &'static str { "TextReplace" }
    fn description(&self) -> &'static str { "Applies custom find-and-replace string rules to outgoing messages." }

    fn on_before_send(&self, _channel: u64, content: String, cfg: &DarkcordConfig) -> String {
        Self::apply_rules(content, cfg)
    }

    fn on_before_edit(&self, _channel: u64, _msg: u64, content: String, cfg: &DarkcordConfig) -> String {
        Self::apply_rules(content, cfg)
    }
}

// ---------------------------------------------------------------------------
// 7. toneIndicators
// ---------------------------------------------------------------------------
pub struct ToneIndicatorsPlugin;

impl ToneIndicatorsPlugin {
    pub fn lookup(tag: &str) -> Option<&'static str> {
        match tag.to_ascii_lowercase().as_str() {
            "j" => Some("joking"),
            "hj" => Some("half joking"),
            "s" => Some("sarcastic"),
            "srs" => Some("serious"),
            "nsrs" => Some("not serious"),
            "gen" | "g" => Some("genuine"),
            "nm" => Some("not mad"),
            "lh" => Some("lighthearted"),
            "pos" => Some("positive connotation"),
            "neg" => Some("negative connotation"),
            "t" => Some("teasing"),
            "r" => Some("romantic"),
            "p" => Some("platonic"),
            "q" => Some("quote"),
            "ref" => Some("reference"),
            _ => None,
        }
    }
}

impl DarkcordPlugin for ToneIndicatorsPlugin {
    fn id(&self) -> &'static str { "toneIndicators" }
    fn name(&self) -> &'static str { "ToneIndicators" }
    fn description(&self) -> &'static str { "Resolves tone indicator tags such as /j, /s, /srs, and /gen." }
}

// ---------------------------------------------------------------------------
// 8. forwardAnywhere
// ---------------------------------------------------------------------------
pub struct ForwardAnywherePlugin;

impl ForwardAnywherePlugin {
    pub fn format_forward(content: &str, cfg: &DarkcordConfig) -> String {
        let preface = cfg.get_str("forwardAnywhere", "preface", "Forwarded:");
        format!("{preface} {content}")
    }
}

impl DarkcordPlugin for ForwardAnywherePlugin {
    fn id(&self) -> &'static str { "forwardAnywhere" }
    fn name(&self) -> &'static str { "ForwardAnywhere" }
    fn description(&self) -> &'static str { "Formats forwarded message content with a configurable preface." }
}

// ---------------------------------------------------------------------------
// 9. title
// ---------------------------------------------------------------------------
pub struct TitlePlugin;

impl TitlePlugin {
    pub fn format_window_title(base: &str, cfg: &DarkcordConfig) -> String {
        let prefix = cfg.get_str("title", "prefix", "DARKCORD");
        if prefix.trim().is_empty() {
            base.to_string()
        } else {
            format!("{prefix} — {base}")
        }
    }
}

impl DarkcordPlugin for TitlePlugin {
    fn id(&self) -> &'static str { "title" }
    fn name(&self) -> &'static str { "Title" }
    fn description(&self) -> &'static str { "Adds a configurable prefix to the window title." }
}

// ---------------------------------------------------------------------------
// 10. copyEmojiMarkdown
// ---------------------------------------------------------------------------
pub struct CopyEmojiMarkdownPlugin;

impl CopyEmojiMarkdownPlugin {
    pub fn format_emoji(name: &str, unicode: Option<&str>, cfg: &DarkcordConfig) -> String {
        if cfg.get_bool("copyEmojiMarkdown", "copyUnicode", true) {
            if let Some(u) = unicode {
                return u.to_string();
            }
        }
        format!(":{}:", name.trim_matches(':'))
    }
}

impl DarkcordPlugin for CopyEmojiMarkdownPlugin {
    fn id(&self) -> &'static str { "copyEmojiMarkdown" }
    fn name(&self) -> &'static str { "CopyEmojiMarkdown" }
    fn description(&self) -> &'static str { "Copies default emojis as raw unicode characters instead of :name:." }
}

// ---------------------------------------------------------------------------
// 11. fixFileExtensions
// ---------------------------------------------------------------------------
pub struct FixFileExtensionsPlugin;

impl FixFileExtensionsPlugin {
    pub fn normalize_filename(filename: &str) -> String {
        let lower = filename.to_ascii_lowercase();
        if let Some(stem) = lower.strip_suffix(".jfif") {
            let orig_stem = &filename[..stem.len()];
            return format!("{orig_stem}.jpg");
        }
        if let Some(stem) = lower.strip_suffix(".jpeg") {
            let orig_stem = &filename[..stem.len()];
            return format!("{orig_stem}.jpg");
        }
        if let Some(stem) = lower.strip_suffix(".qt") {
            let orig_stem = &filename[..stem.len()];
            return format!("{orig_stem}.mov");
        }
        filename.to_string()
    }
}

impl DarkcordPlugin for FixFileExtensionsPlugin {
    fn id(&self) -> &'static str { "fixFileExtensions" }
    fn name(&self) -> &'static str { "FixFileExtensions" }
    fn description(&self) -> &'static str { "Renames uncommon file extensions (.jfif, .jpeg, .qt) to widely supported ones." }
}

// ---------------------------------------------------------------------------
// 12. imageFilename
// ---------------------------------------------------------------------------
pub struct ImageFilenamePlugin;

impl ImageFilenamePlugin {
    pub fn display_label(url: &str, filename: &str, cfg: &DarkcordConfig) -> String {
        let show_full = cfg.get_bool("imageFilename", "showFullUrl", false);
        let is_gif = url.to_ascii_lowercase().contains(".gif")
            || filename.to_ascii_lowercase().ends_with(".gif");
        if show_full || is_gif {
            url.to_string()
        } else {
            filename.to_string()
        }
    }
}

impl DarkcordPlugin for ImageFilenamePlugin {
    fn id(&self) -> &'static str { "imageFilename" }
    fn name(&self) -> &'static str { "ImageFilename" }
    fn description(&self) -> &'static str { "Shows the original filename or full URL on image attachments." }
}

// ---------------------------------------------------------------------------
// 13. reverseImageSearch
// ---------------------------------------------------------------------------
pub struct ReverseImageSearchPlugin;

impl ReverseImageSearchPlugin {
    pub fn build_search_url(image_url: &str, engine: &str) -> String {
        let encoded = image_url
            .replace('%', "%25")
            .replace(':', "%3A")
            .replace('/', "%2F")
            .replace('?', "%3F")
            .replace('&', "%26")
            .replace('=', "%3D");
        match engine.to_ascii_lowercase().as_str() {
            "tineye" => format!("https://tineye.com/search?url={encoded}"),
            "saucenao" => format!("https://saucenao.com/search.php?url={encoded}"),
            "yandex" => format!("https://yandex.com/images/search?rpt=imageview&url={encoded}"),
            _ => format!("https://lens.google.com/uploadbyurl?url={encoded}"),
        }
    }
}

impl DarkcordPlugin for ReverseImageSearchPlugin {
    fn id(&self) -> &'static str { "reverseImageSearch" }
    fn name(&self) -> &'static str { "ReverseImageSearch" }
    fn description(&self) -> &'static str { "Builds reverse image search links for Google Lens, TinEye, SauceNAO, and Yandex." }
}

// ---------------------------------------------------------------------------
// 14. privateSearchEngine.desktop
// ---------------------------------------------------------------------------
pub struct PrivateSearchEnginePlugin;

impl PrivateSearchEnginePlugin {
    pub fn search_url(query: &str, cfg: &DarkcordConfig) -> String {
        let engine = cfg.get_str("privateSearchEngine.desktop", "engine", "duckduckgo");
        let q = query.trim().replace(' ', "+");
        match engine.to_ascii_lowercase().as_str() {
            "brave" => format!("https://search.brave.com/search?q={q}"),
            "startpage" => format!("https://www.startpage.com/do/search?q={q}"),
            "searxng" => format!("https://searx.be/search?q={q}"),
            _ => format!("https://duckduckgo.com/?q={q}"),
        }
    }
}

impl DarkcordPlugin for PrivateSearchEnginePlugin {
    fn id(&self) -> &'static str { "privateSearchEngine.desktop" }
    fn name(&self) -> &'static str { "PrivateSearchEngine" }
    fn description(&self) -> &'static str { "Routes private search queries to DuckDuckGo, Brave, Startpage, or SearXNG." }
}

// ---------------------------------------------------------------------------
// 15. openInApp
// ---------------------------------------------------------------------------
pub struct OpenInAppPlugin;

impl OpenInAppPlugin {
    pub fn rewrite_to_native_uri(url: &str) -> Option<String> {
        static RE_SPOTIFY: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^https?://open\.spotify\.com/(track|album|playlist|artist|episode|show)/([A-Za-z0-9]+)").unwrap());
        if let Some(caps) = RE_SPOTIFY.captures(url) {
            return Some(format!("spotify:{}:{}", &caps[1], &caps[2]));
        }
        if let Some(rest) = url.strip_prefix("https://store.steampowered.com/") {
            return Some(format!("steam://openurl/https://store.steampowered.com/{rest}"));
        }
        None
    }
}

impl DarkcordPlugin for OpenInAppPlugin {
    fn id(&self) -> &'static str { "openInApp" }
    fn name(&self) -> &'static str { "OpenInApp" }
    fn description(&self) -> &'static str { "Rewrites supported web URLs (Spotify, Steam) into native desktop app URIs." }
}

// ---------------------------------------------------------------------------
// 16. openInMpv
// ---------------------------------------------------------------------------
pub struct OpenInMpvPlugin;

impl OpenInMpvPlugin {
    pub fn build_mpv_args(url: &str, cfg: &DarkcordConfig) -> Vec<String> {
        let mut args = vec!["--force-window=immediate".to_string()];
        let extra = cfg.get_str("openInMpv", "extraFlags", "");
        for flag in extra.split_whitespace() {
            args.push(flag.to_string());
        }
        args.push(url.to_string());
        args
    }
}

impl DarkcordPlugin for OpenInMpvPlugin {
    fn id(&self) -> &'static str { "openInMpv" }
    fn name(&self) -> &'static str { "OpenInMpv" }
    fn description(&self) -> &'static str { "Builds mpv player command arguments for opening video links externally." }
}

// ---------------------------------------------------------------------------
// 17. viewIcons
// ---------------------------------------------------------------------------
pub struct ViewIconsPlugin;

impl ViewIconsPlugin {
    pub fn preferred_size(cfg: &DarkcordConfig) -> u32 {
        cfg.get_str("viewIcons", "imgSize", "1024")
            .parse::<u32>()
            .unwrap_or(1024)
            .clamp(16, 4096)
    }
    pub fn icon_url(base_no_ext: &str, animated: bool, size: u32, cfg: &DarkcordConfig) -> String {
        let ext = if animated {
            "gif".to_string()
        } else {
            cfg.get_str("viewIcons", "format", "webp")
        };
        let effective = if size == 0 { Self::preferred_size(cfg) } else { size.clamp(16, 4096) };
        format!("{base_no_ext}.{ext}?size={effective}")
    }
}

impl DarkcordPlugin for ViewIconsPlugin {
    fn id(&self) -> &'static str { "viewIcons" }
    fn name(&self) -> &'static str { "ViewIcons" }
    fn description(&self) -> &'static str { "Formats full-resolution avatar and server icon URLs with preferred image format." }
}

// ---------------------------------------------------------------------------
// 18. unlockedAvatarZoom
// ---------------------------------------------------------------------------
pub struct UnlockedAvatarZoomPlugin;

impl UnlockedAvatarZoomPlugin {
    pub fn zoom_multiplier(cfg: &DarkcordConfig) -> f32 {
        cfg.get_value("unlockedAvatarZoom", "zoomMultiplier")
            .and_then(|v| v.as_f64())
            .map(|n| (n as f32).clamp(1.0, 16.0))
            .unwrap_or(4.0)
    }
}

impl DarkcordPlugin for UnlockedAvatarZoomPlugin {
    fn id(&self) -> &'static str { "unlockedAvatarZoom" }
    fn name(&self) -> &'static str { "UnlockedAvatarZoom" }
    fn description(&self) -> &'static str { "Increases the maximum zoom multiplier when inspecting avatars." }
}

// ---------------------------------------------------------------------------
// 19. silenceUsers
// ---------------------------------------------------------------------------
pub struct SilenceUsersPlugin;

impl SilenceUsersPlugin {
    pub fn is_silenced(user_id: u64, cfg: &DarkcordConfig) -> bool {
        let list = cfg.get_str("silenceUsers", "userIds", "");
        let target = user_id.to_string();
        list.split(|c: char| c == ',' || c.is_whitespace())
            .any(|id| !id.is_empty() && id == target)
    }
}

impl DarkcordPlugin for SilenceUsersPlugin {
    fn id(&self) -> &'static str { "silenceUsers" }
    fn name(&self) -> &'static str { "SilenceUsers" }
    fn description(&self) -> &'static str { "Silences ping notifications from configured Discord user IDs." }
}

// ---------------------------------------------------------------------------
// 20. noReplyMention
// ---------------------------------------------------------------------------
pub struct NoReplyMentionPlugin;

impl NoReplyMentionPlugin {
    pub fn should_ping_reply(author_id: u64, cfg: &DarkcordConfig) -> bool {
        let exempt = cfg.get_str("noReplyMention", "userList", "");
        let target = author_id.to_string();
        exempt
            .split(|c: char| c == ',' || c.is_whitespace())
            .any(|id| !id.is_empty() && id == target)
    }
}

impl DarkcordPlugin for NoReplyMentionPlugin {
    fn id(&self) -> &'static str { "noReplyMention" }
    fn name(&self) -> &'static str { "NoReplyMention" }
    fn description(&self) -> &'static str { "Disables reply pings by default except for exempted user IDs." }
}

// ---------------------------------------------------------------------------
// 21. noBlockedMessages
// ---------------------------------------------------------------------------
pub struct NoBlockedMessagesPlugin;

impl NoBlockedMessagesPlugin {
    pub fn should_hide(author_id: u64, is_blocked: bool, is_ignored: bool, cfg: &DarkcordConfig) -> bool {
        if is_blocked {
            return true;
        }
        let hide_ignored = cfg.get_bool("noBlockedMessages", "ignoreUsers", false);
        let _ = author_id;
        hide_ignored && is_ignored
    }
}

impl DarkcordPlugin for NoBlockedMessagesPlugin {
    fn id(&self) -> &'static str { "noBlockedMessages" }
    fn name(&self) -> &'static str { "NoBlockedMessages" }
    fn description(&self) -> &'static str { "Hides messages from blocked users (and optionally ignored users)." }
}

// ---------------------------------------------------------------------------
// 22. noMaskedUrlPaste
// ---------------------------------------------------------------------------
pub struct NoMaskedUrlPastePlugin;

impl NoMaskedUrlPastePlugin {
    pub fn unwrap_masked_links(content: &str) -> String {
        static RE_MASKED: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"\[[^\]]+\]\((https?://[^)\s]+)\)").unwrap());
        RE_MASKED.replace_all(content, "$1").into_owned()
    }
}

impl DarkcordPlugin for NoMaskedUrlPastePlugin {
    fn id(&self) -> &'static str { "noMaskedUrlPaste" }
    fn name(&self) -> &'static str { "NoMaskedUrlPaste" }
    fn description(&self) -> &'static str { "Unwraps markdown masked links back to raw URLs." }

    fn on_before_send(&self, _channel: u64, content: String, _cfg: &DarkcordConfig) -> String {
        Self::unwrap_masked_links(&content)
    }
}

// ---------------------------------------------------------------------------
// 23. fixCodeblockGap
// ---------------------------------------------------------------------------
pub struct FixCodeblockGapPlugin;

impl FixCodeblockGapPlugin {
    pub fn collapse_gap(content: &str) -> String {
        static RE_GAP: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"```\n{2,}").unwrap());
        RE_GAP.replace_all(content, "```\n").into_owned()
    }
}

impl DarkcordPlugin for FixCodeblockGapPlugin {
    fn id(&self) -> &'static str { "fixCodeblockGap" }
    fn name(&self) -> &'static str { "FixCodeblockGap" }
    fn description(&self) -> &'static str { "Removes extra blank lines directly after closing codeblock fences." }

    fn on_before_send(&self, _channel: u64, content: String, _cfg: &DarkcordConfig) -> String {
        Self::collapse_gap(&content)
    }
}

// ---------------------------------------------------------------------------
// 24. betterGifAltText
// ---------------------------------------------------------------------------
pub struct BetterGifAltTextPlugin;

impl BetterGifAltTextPlugin {
    pub fn alt_text_from_url(url: &str) -> String {
        let base = url.split('?').next().unwrap_or(url);
        let file = base.rsplit('/').next().unwrap_or("GIF");
        let stem = file
            .strip_suffix(".gif")
            .or_else(|| file.strip_suffix(".GIF"))
            .unwrap_or(file);
        let readable = stem.replace(['-', '_'], " ").trim().to_string();
        if readable.is_empty() {
            "GIF".to_string()
        } else {
            readable
        }
    }
}

impl DarkcordPlugin for BetterGifAltTextPlugin {
    fn id(&self) -> &'static str { "betterGifAltText" }
    fn name(&self) -> &'static str { "BetterGifAltText" }
    fn description(&self) -> &'static str { "Generates readable alt text for GIFs from their filename slug." }
}

// ---------------------------------------------------------------------------
// 25. realtimeTimestamps
// ---------------------------------------------------------------------------
pub struct RealtimeTimestampsPlugin;

impl RealtimeTimestampsPlugin {
    pub fn format_hms(unix_secs: u64) -> String {
        let secs_in_day = unix_secs % 86_400;
        let h = secs_in_day / 3600;
        let m = (secs_in_day % 3600) / 60;
        let s = secs_in_day % 60;
        format!("{h:02}:{m:02}:{s:02}")
    }
    pub fn format_with_cfg(unix_secs: u64, cfg: &DarkcordConfig) -> String {
        let secs_in_day = unix_secs % 86_400;
        let h24 = secs_in_day / 3600;
        let m = (secs_in_day % 3600) / 60;
        let s = secs_in_day % 60;
        let fmt = cfg.get_str("realtimeTimestamps", "format", "HH:mm:ss");
        if fmt == "h:mm:ss A" {
            let (h12, ampm) = match h24 {
                0 => (12, "AM"),
                1..=11 => (h24, "AM"),
                12 => (12, "PM"),
                _ => (h24 - 12, "PM"),
            };
            format!("{h12}:{m:02}:{s:02} {ampm}")
        } else {
            format!("{h24:02}:{m:02}:{s:02}")
        }
    }
    pub fn show_in_tooltip(cfg: &DarkcordConfig) -> bool {
        cfg.get_bool("realtimeTimestamps", "showInTooltip", true)
    }
    pub fn show_in_compact(cfg: &DarkcordConfig) -> bool {
        cfg.get_bool("realtimeTimestamps", "showInCompact", true)
    }
}

impl DarkcordPlugin for RealtimeTimestampsPlugin {
    fn id(&self) -> &'static str { "realtimeTimestamps" }
    fn name(&self) -> &'static str { "RealtimeTimestamps" }
    fn description(&self) -> &'static str { "Formats message timestamps with live HH:MM:SS seconds precision." }
}

// ---------------------------------------------------------------------------
// 26. customIdle
// ---------------------------------------------------------------------------
pub struct CustomIdlePlugin;

impl CustomIdlePlugin {
    /// Returns idle timeout in seconds (`0` disables auto-idle).
    pub fn idle_timeout_secs(cfg: &DarkcordConfig) -> u64 {
        let mins = cfg
            .get_value("customIdle", "idleTimeout")
            .and_then(|v| v.as_u64())
            .unwrap_or(10);
        mins.saturating_mul(60)
    }
}

impl DarkcordPlugin for CustomIdlePlugin {
    fn id(&self) -> &'static str { "customIdle" }
    fn name(&self) -> &'static str { "CustomIdle" }
    fn description(&self) -> &'static str { "Sets custom minutes before going idle (0 to disable auto-idle)." }
}

// ---------------------------------------------------------------------------
// 27. voiceHighQuality
// ---------------------------------------------------------------------------
pub struct VoiceHighQualityPlugin;

impl VoiceHighQualityPlugin {
    pub fn bitrate_kbps(cfg: &DarkcordConfig) -> u32 {
        cfg.get_value("voiceHighQuality", "bitrateKbps")
            .and_then(|v| v.as_u64())
            .map(|n| (n as u32).clamp(8, 510))
            .unwrap_or(510)
    }
}

impl DarkcordPlugin for VoiceHighQualityPlugin {
    fn id(&self) -> &'static str { "voiceHighQuality" }
    fn name(&self) -> &'static str { "VoiceHighQuality" }
    fn description(&self) -> &'static str { "Targets up to 510 kbps Opus audio bitrate for voice channels." }
}

// ---------------------------------------------------------------------------
// 28. streamingCodecDisabler
// ---------------------------------------------------------------------------
pub struct StreamingCodecDisablerPlugin;

impl StreamingCodecDisablerPlugin {
    pub fn filter_codecs(codecs: &[&str]) -> Vec<String> {
        codecs
            .iter()
            .filter(|c| !c.eq_ignore_ascii_case("av1"))
            .map(|c| c.to_string())
            .collect()
    }
}

impl DarkcordPlugin for StreamingCodecDisablerPlugin {
    fn id(&self) -> &'static str { "streamingCodecDisabler" }
    fn name(&self) -> &'static str { "StreamingCodecDisabler" }
    fn description(&self) -> &'static str { "Prevents AV1 from being negotiated for screen sharing streams." }
}

// ---------------------------------------------------------------------------
// 29. webCordHardened
// ---------------------------------------------------------------------------
pub struct WebCordHardenedPlugin;

impl WebCordHardenedPlugin {
    pub fn is_telemetry_url(url: &str) -> bool {
        let lower = url.to_ascii_lowercase();
        const BLOCKED: &[&str] = &[
            "/api/v9/science",
            "/api/v10/science",
            "/api/v9/track",
            "/api/v10/track",
            "/api/v9/metrics",
            "/api/v10/metrics",
            "/science",
            "/track",
            "/tracing",
            "/metrics",
            "/error-reporting",
            "/analytics",
            "/diagnostics",
            "/cdn-cgi/",
            "sentry.io",
            "discord.com/error-reporting-proxy",
            "telemetry.",
            "browser-intake-datadoghq.com",
            "amplitude.com",
            "mixpanel.com",
            "segment.io",
            "segment.com",
            "google-analytics.com",
            "googletagmanager.com",
            "doubleclick.net",
            "bugsnag.com",
            "rollbar.com",
            "branch.io",
        ];
        BLOCKED.iter().any(|p| lower.contains(p))
    }

    pub fn is_unsafe_protocol(url: &str) -> bool {
        let trimmed = url.trim();
        let Some((scheme, _)) = trimmed.split_once(':') else {
            return false;
        };
        if scheme.contains('/') || scheme.contains('.') {
            return false;
        }
        let s = scheme.to_ascii_lowercase();
        !matches!(s.as_str(), "https" | "http" | "mailto" | "tel" | "sms" | "discord")
    }

    pub fn strip_tracking_params(url: &str) -> String {
        let Some((base, query_and_frag)) = url.split_once('?') else {
            return url.to_string();
        };
        let (query, frag) = match query_and_frag.split_once('#') {
            Some((q, f)) => (q, Some(f)),
            None => (query_and_frag, None),
        };
        const TRACKING: &[&str] = &[
            "utm_source", "utm_medium", "utm_campaign", "utm_term", "utm_content", "utm_id",
            "fbclid", "gclid", "yclid", "msclkid", "mc_cid", "mc_eid", "_hsenc", "_hsmi",
        ];
        let kept: Vec<&str> = query
            .split('&')
            .filter(|kv| {
                let k = kv.split('=').next().unwrap_or("").to_ascii_lowercase();
                !k.is_empty() && !TRACKING.contains(&k.as_str())
            })
            .collect();
        let mut out = base.to_string();
        if !kept.is_empty() {
            out.push('?');
            out.push_str(&kept.join("&"));
        }
        if let Some(f) = frag {
            out.push('#');
            out.push_str(f);
        }
        out
    }
}

impl DarkcordPlugin for WebCordHardenedPlugin {
    fn id(&self) -> &'static str { "webCordHardened" }
    fn name(&self) -> &'static str { "WebCordHardened" }
    fn description(&self) -> &'static str { "Adds WebCord privacy & security hardening: blocks telemetry/trackers, strips tracking params, and blocks unsafe protocols." }
}

// ---------------------------------------------------------------------------
// 30. alwaysTrust
// ---------------------------------------------------------------------------
pub struct AlwaysTrustPlugin;

impl AlwaysTrustPlugin {
    pub fn should_skip_warning(url: &str, cfg: &DarkcordConfig) -> bool {
        if !cfg.is_enabled("alwaysTrust") {
            return false;
        }
        url.starts_with("https://") || url.starts_with("http://")
    }
}

impl DarkcordPlugin for AlwaysTrustPlugin {
    fn id(&self) -> &'static str { "alwaysTrust" }
    fn name(&self) -> &'static str { "AlwaysTrust" }
    fn description(&self) -> &'static str { "Skips untrusted-domain confirmation popups when opening HTTP/HTTPS links." }
}

pub fn wave2_logic_plugins() -> Vec<Box<dyn DarkcordPlugin>> {
    vec![
        Box::new(BaseDecoderPlugin),
        Box::new(NormalizeMessageLinksPlugin),
        Box::new(SendTimestampsPlugin),
        Box::new(DontRoundMyTimestampsPlugin),
        Box::new(BetterTimeMentionPlugin),
        Box::new(TextReplacePlugin),
        Box::new(ToneIndicatorsPlugin),
        Box::new(ForwardAnywherePlugin),
        Box::new(TitlePlugin),
        Box::new(CopyEmojiMarkdownPlugin),
        Box::new(FixFileExtensionsPlugin),
        Box::new(ImageFilenamePlugin),
        Box::new(ReverseImageSearchPlugin),
        Box::new(PrivateSearchEnginePlugin),
        Box::new(OpenInAppPlugin),
        Box::new(OpenInMpvPlugin),
        Box::new(ViewIconsPlugin),
        Box::new(UnlockedAvatarZoomPlugin),
        Box::new(SilenceUsersPlugin),
        Box::new(NoReplyMentionPlugin),
        Box::new(NoBlockedMessagesPlugin),
        Box::new(NoMaskedUrlPastePlugin),
        Box::new(FixCodeblockGapPlugin),
        Box::new(BetterGifAltTextPlugin),
        Box::new(RealtimeTimestampsPlugin),
        Box::new(CustomIdlePlugin),
        Box::new(VoiceHighQualityPlugin),
        Box::new(StreamingCodecDisablerPlugin),
        Box::new(WebCordHardenedPlugin),
        Box::new(AlwaysTrustPlugin),
    ]
}
