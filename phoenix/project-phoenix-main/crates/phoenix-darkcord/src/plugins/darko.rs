//! Native Rust ports of 24 custom Darkcord / Darko plugins from `src/darkcordplugins/`,
//! including the full local detection engine for **Darko's Link Checker** (`darkosLinkChecker`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use parking_lot::Mutex;
use regex::Regex;

use crate::config::DarkcordConfig;
use crate::{DarkcordPlugin, PluginNotification};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkSeverity {
    Safe,
    Suspicious,
    Dangerous,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkCheckResult {
    pub url: String,
    pub hostname: String,
    pub severity: LinkSeverity,
    pub is_bad: bool,
    pub reasons: Vec<String>,
}

const IP_LOGGER_DOMAINS: &[&str] = &[
    "grabify.link", "iplogger.org", "iplogger.com", "iplogger.ru", "iplogger.co",
    "iplogger.info", "iplogger.cn", "2no.co", "yip.su", "blasze.tk", "blasze.com",
    "ps3cfw.com", "bmwforum.co", "leancoding.co", "spottyfly.com", "stopify.co",
    "lovebird.guru", "trulove.guru", "dateing.club", "shrekis.life", "headshot.monster",
    "gaming-at-my.best", "programming.monster", "yourmy.monster", "imageshare.best",
    "screenshot.best", "gamingfun.me", "catsnthing.com", "catsnthings.fun",
    "curiouscat.club", "joinmy.site", "fortnitechat.site", "fortnight.space",
    "freegiftcards.co", "xda-developers.us", "quickmessage.us", "fortniterewards.com",
    "canarytokens.com", "canarytokens.org", "ezstat.ru", "ipgrabber.ru", "iplist.ru",
    "02ip.ru", "iplis.ru", "grabify.icu", "otherhalf.life", "datasrc.info",
    "mymassive.yachts", "stonks.fun", "photovault.pics", "foot.wiki", "gamergirl.pro",
    "picshost.info", "pichost.pics", "imghost.pics", "imagehub.fun", "picz.in",
    "grabify.me", "tracker.gg-free.com", "maper.info", "wl.gl", "ed.tc", "bc.vc",
    "urlz.fr", "logger.icu", "ip.grab.icu", "ip-tracker.org",
];

const SHORTENER_DOMAINS: &[&str] = &[
    "bit.ly", "tinyurl.com", "t.co", "is.gd", "v.gd", "rb.gy", "shorturl.at",
    "cutt.ly", "ow.ly", "rebrand.ly", "tiny.cc", "goo.gl", "buff.ly", "bl.ink",
    "lnkd.in", "s.id", "shorte.st", "adf.ly", "cli.re", "clck.ru", "t.ly", "dub.sh",
];

const DANGEROUS_EXTENSIONS: &[&str] = &[
    ".exe", ".scr", ".bat", ".cmd", ".msi", ".ps1", ".vbs", ".vbe", ".hta", ".jar",
    ".dll", ".apk", ".dmg", ".iso", ".lnk", ".pif", ".reg", ".wsf", ".wsh", ".cpl",
];

const SUSPICIOUS_TLDS: &[&str] = &[
    ".tk", ".ml", ".ga", ".cf", ".gq", ".top", ".xyz", ".click", ".zip", ".mov",
    ".loan", ".work", ".rest", ".monster", ".icu", ".buzz",
];

const ZERO_WIDTH_CHARS: &[char] = &[
    '\u{200B}', '\u{200C}', '\u{200D}', '\u{200E}', '\u{200F}', '\u{2060}', '\u{FEFF}',
];

static URL_EXTRACT_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"https?://[^\s<>"'`)\]]+"#).expect("url extract regex"));
static PHISH_DISCORD_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(dlscord|discorcl|disc0rd|dicsord|disordapp|discord-?nitro|free-?nitro|nitro-?gift|nitro-?drop)").expect("phish discord regex"));
static PHISH_STEAM_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(steamcommu[nr]l?ty|stearncommunity|steancommunity|steam-?gift|free-?steam)").expect("phish steam regex"));
static PHISH_ROBLOX_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(r0blox|free-?robux|robux-?gen)").expect("phish roblox regex"));
static PHISH_LOGGER_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(canarytokens|grabify|iplogger|ipgrabber|2no\.co)").expect("phish logger regex"));
static PHISH_CREDS_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(claim|verify|secure|login|airdrop|giveaway).*(discord|steam|nitro|crypto|wallet|metamask|coinbase|binance)").expect("phish creds regex"));
static IPV4_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\d{1,3}(\.\d{1,3}){3}$").expect("ipv4 regex"));
static RAW_USER_ID_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\d{17,20}$").expect("user id regex"));

static FLAGGED_LINKS: LazyLock<Mutex<BTreeMap<String, LinkCheckResult>>> =
    LazyLock::new(|| Mutex::new(BTreeMap::new()));
static SENT_CACHE: LazyLock<Mutex<BTreeMap<u64, (u64, String)>>> =
    LazyLock::new(|| Mutex::new(BTreeMap::new()));
static LAST_SEEN: LazyLock<Mutex<BTreeMap<u64, i64>>> =
    LazyLock::new(|| Mutex::new(BTreeMap::new()));
static TYPING_FRIENDS: LazyLock<Mutex<BTreeSet<(u64, u64)>>> =
    LazyLock::new(|| Mutex::new(BTreeSet::new()));

fn normalize_host(host: &str) -> String {
    host.trim()
        .to_ascii_lowercase()
        .trim_start_matches("www.")
        .trim_end_matches('.')
        .to_string()
}

fn is_private_ip(host: &str) -> bool {
    host == "localhost"
        || host == "127.0.0.1"
        || host == "::1"
        || host.starts_with("10.")
        || host.starts_with("192.168.")
        || (host.starts_with("172.")
            && host
                .split('.')
                .nth(1)
                .and_then(|s| s.parse::<u8>().ok())
                .is_some_and(|n| (16..=31).contains(&n)))
}

fn extract_host_and_path(raw: &str) -> Option<(String, String, bool)> {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    let rest = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))?;
    let (authority, path) = match rest.find(['/', '?', '#']) {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, ""),
    };
    let has_userinfo = authority.contains('@');
    let host_port = authority.rsplit('@').next().unwrap_or(authority);
    let host = host_port.split(':').next().unwrap_or(host_port);
    Some((normalize_host(host), path.to_string(), has_userinfo))
}

/// Full local detection engine ported from `src/darkcordplugins/darkosLinkChecker/native.ts`.
pub fn check_url(raw_url: &str) -> LinkCheckResult {
    let trimmed = raw_url.trim().trim_end_matches(['.', ',', ';', ':', '!', '?']);
    let lower = trimmed.to_ascii_lowercase();
    let mut reasons = Vec::new();
    let mut severity = LinkSeverity::Safe;

    let escalate = |sev: &mut LinkSeverity, target: LinkSeverity| {
        if target == LinkSeverity::Dangerous {
            *sev = LinkSeverity::Dangerous;
        } else if *sev == LinkSeverity::Safe {
            *sev = LinkSeverity::Suspicious;
        }
    };

    for bad_scheme in ["javascript:", "data:", "vbscript:", "file:"] {
        if lower.starts_with(bad_scheme) {
            reasons.push(format!("Dangerous URL scheme ({bad_scheme})"));
            escalate(&mut severity, LinkSeverity::Dangerous);
            return LinkCheckResult {
                url: trimmed.to_string(),
                hostname: String::new(),
                severity,
                is_bad: true,
                reasons,
            };
        }
    }

    let Some((host, path, has_userinfo)) = extract_host_and_path(trimmed) else {
        return LinkCheckResult {
            url: trimmed.to_string(),
            hostname: String::new(),
            severity: LinkSeverity::Suspicious,
            is_bad: true,
            reasons: vec!["Invalid or malformed URL".to_string()],
        };
    };

    for bad in IP_LOGGER_DOMAINS {
        let clean_bad = normalize_host(bad);
        if host == clean_bad || host.ends_with(&format!(".{clean_bad}")) {
            reasons.push(format!("Known IP logger / tracker ({clean_bad})"));
            escalate(&mut severity, LinkSeverity::Dangerous);
            break;
        }
    }

    if SHORTENER_DOMAINS.iter().any(|s| host == *s || host.ends_with(&format!(".{s}"))) {
        reasons.push("URL shortener (hides final destination)".to_string());
        escalate(&mut severity, LinkSeverity::Suspicious);
    }

    if IPV4_RE.is_match(&host) && !is_private_ip(&host) {
        reasons.push(format!("Direct raw IP address URL ({host})"));
        escalate(&mut severity, LinkSeverity::Suspicious);
    }

    if host.contains("xn--") {
        reasons.push("Punycode/IDN lookalike domain (possible homograph attack)".to_string());
        escalate(&mut severity, LinkSeverity::Suspicious);
    }

    if has_userinfo {
        reasons.push("URL contains embedded credentials/@ spoofing".to_string());
        escalate(&mut severity, LinkSeverity::Suspicious);
    }

    let is_legit_discord = host == "discord.com"
        || host.ends_with(".discord.com")
        || host == "discordapp.com"
        || host.ends_with(".discordapp.com")
        || host == "discord.gg"
        || host == "discord.media"
        || host == "discordapp.net";
    let is_legit_steam = host == "steamcommunity.com"
        || host == "store.steampowered.com"
        || host == "steampowered.com"
        || host.ends_with(".steampowered.com");
    let is_legit_roblox = host == "roblox.com" || host.ends_with(".roblox.com");

    if !is_legit_discord && PHISH_DISCORD_RE.is_match(&lower) {
        reasons.push("Suspected Discord phishing / free Nitro scam".to_string());
        escalate(&mut severity, LinkSeverity::Dangerous);
    }
    if !is_legit_steam && PHISH_STEAM_RE.is_match(&lower) {
        reasons.push("Suspected Steam phishing domain".to_string());
        escalate(&mut severity, LinkSeverity::Dangerous);
    }
    if !is_legit_roblox && PHISH_ROBLOX_RE.is_match(&lower) {
        reasons.push("Suspected Roblox phishing / scam domain".to_string());
        escalate(&mut severity, LinkSeverity::Dangerous);
    }
    if PHISH_LOGGER_RE.is_match(&lower) && !reasons.iter().any(|r| r.contains("IP logger")) {
        reasons.push("Known IP logger / tracking token".to_string());
        escalate(&mut severity, LinkSeverity::Dangerous);
    }
    if !is_legit_discord && !is_legit_steam && PHISH_CREDS_RE.is_match(&lower) {
        reasons.push("Phishing / credential-theft keyword pattern".to_string());
        escalate(&mut severity, LinkSeverity::Suspicious);
    }

    let path_only = path.split(['?', '#']).next().unwrap_or("");
    for ext in DANGEROUS_EXTENSIONS {
        if path_only.ends_with(ext) {
            reasons.push(format!("Direct link to executable/dangerous file ({ext})"));
            escalate(&mut severity, LinkSeverity::Dangerous);
            break;
        }
    }

    for tld in SUSPICIOUS_TLDS {
        if host.ends_with(tld) {
            reasons.push(format!("High-abuse TLD ({tld})"));
            escalate(&mut severity, LinkSeverity::Suspicious);
            break;
        }
    }

    let result = LinkCheckResult {
        url: trimmed.to_string(),
        hostname: host,
        is_bad: severity != LinkSeverity::Safe,
        severity,
        reasons,
    };

    if result.is_bad {
        FLAGGED_LINKS.lock().insert(result.url.clone(), result.clone());
    }
    result
}

pub fn scan_all_message_links(content: &str) -> Vec<LinkCheckResult> {
    URL_EXTRACT_RE
        .find_iter(content)
        .map(|m| check_url(m.as_str()))
        .collect()
}

pub fn check_message_links(content: &str) -> Vec<LinkCheckResult> {
    scan_all_message_links(content)
        .into_iter()
        .filter(|r| r.is_bad)
        .collect()
}

pub fn flagged_links() -> Vec<LinkCheckResult> {
    FLAGGED_LINKS.lock().values().cloned().collect()
}

pub struct DarkosLinkCheckerPlugin;
impl DarkcordPlugin for DarkosLinkCheckerPlugin {
    fn id(&self) -> &'static str { "darkosLinkChecker" }
    fn name(&self) -> &'static str { "Darko's Link Checker" }
    fn description(&self) -> &'static str { "Scans links for IP loggers, phishing lookalikes, shorteners, dangerous file extensions, and IDN tricks." }

    fn on_message_received(&self, _channel: u64, _author: u64, content: &str, _cfg: &DarkcordConfig) -> Option<PluginNotification> {
        let bad = check_message_links(content);
        let first = bad.first()?;
        let label = match first.severity {
            LinkSeverity::Dangerous => "DANGEROUS LINK",
            LinkSeverity::Suspicious => "SUSPICIOUS LINK",
            LinkSeverity::Safe => return None,
        };
        Some(PluginNotification {
            plugin: self.id(),
            title: label.to_string(),
            body: format!("{} — {}", first.url, first.reasons.join(" | ")),
        })
    }
}

pub struct ZeroWidthSanitizerPlugin;
impl ZeroWidthSanitizerPlugin {
    pub fn strip(content: &str) -> String {
        content
            .chars()
            .filter(|c| !ZERO_WIDTH_CHARS.contains(c))
            .collect()
    }
}
impl DarkcordPlugin for ZeroWidthSanitizerPlugin {
    fn id(&self) -> &'static str { "zeroWidthSanitizer" }
    fn name(&self) -> &'static str { "ZeroWidthSanitizer" }
    fn description(&self) -> &'static str { "Removes invisible zero-width characters to prevent fingerprinting and tracking." }
    fn on_before_send(&self, _channel: u64, content: String, _cfg: &DarkcordConfig) -> String {
        Self::strip(&content)
    }
    fn on_before_edit(&self, _channel: u64, _msg: u64, content: String, _cfg: &DarkcordConfig) -> String {
        Self::strip(&content)
    }
}

pub struct AbbreviationPlugin;
impl AbbreviationPlugin {
    pub fn expand(content: &str, cfg: &DarkcordConfig) -> String {
        let Some(map) = cfg.settings.get("abreviation").and_then(|m| m.get("map")).and_then(|v| v.as_object()) else {
            return content.to_string();
        };
        let case_sensitive = cfg.get_bool("abreviation", "caseSensitive", false);
        let match_mode = cfg.get_str("abreviation", "matchMode", "word");
        if match_mode == "exact" {
            let trimmed = content.trim();
            if let Some(val) = map.iter().find_map(|(k, v)| {
                let matched = if case_sensitive {
                    k == trimmed
                } else {
                    k.eq_ignore_ascii_case(trimmed)
                };
                if matched { v.as_str() } else { None }
            }) {
                return val.to_string();
            }
            return content.to_string();
        }
        content
            .split(' ')
            .map(|word| {
                map.iter()
                    .find_map(|(k, v)| {
                        let matched = if case_sensitive {
                            k == word
                        } else {
                            k.eq_ignore_ascii_case(word)
                        };
                        if matched { v.as_str() } else { None }
                    })
                    .unwrap_or(word)
                    .to_string()
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
}
impl DarkcordPlugin for AbbreviationPlugin {
    fn id(&self) -> &'static str { "abreviation" }
    fn name(&self) -> &'static str { "Abbreviation" }
    fn description(&self) -> &'static str { "Expands configured shorthand abbreviations into full text before sending." }
    fn on_before_send(&self, _channel: u64, content: String, cfg: &DarkcordConfig) -> String {
        Self::expand(&content, cfg)
    }
}

pub struct AntiNicknamePlugin;
impl AntiNicknamePlugin {
    pub fn desired_nickname(guild_id: u64, cfg: &DarkcordConfig) -> Option<String> {
        let val = cfg.get_str("antiNickname", &format!("guild_{guild_id}"), "");
        (!val.is_empty()).then_some(val)
    }
}
impl DarkcordPlugin for AntiNicknamePlugin {
    fn id(&self) -> &'static str { "antiNickname" }
    fn name(&self) -> &'static str { "AntiNickname" }
    fn description(&self) -> &'static str { "Tracks preferred nicknames to reset forced server nickname changes." }
}

pub struct AntiDeleteMessagePlugin;
impl AntiDeleteMessagePlugin {
    pub fn cache_sent(channel_id: u64, msg_id: u64, content: String) {
        let mut cache = SENT_CACHE.lock();
        cache.insert(msg_id, (channel_id, content));
        if cache.len() > 500 {
            if let Some(&oldest) = cache.keys().next() {
                cache.remove(&oldest);
            }
        }
    }
    pub fn recall_deleted(msg_id: u64) -> Option<(u64, String)> {
        SENT_CACHE.lock().remove(&msg_id)
    }
}
impl DarkcordPlugin for AntiDeleteMessagePlugin {
    fn id(&self) -> &'static str { "antiDeleteMessage" }
    fn name(&self) -> &'static str { "AntiDeleteMessage" }
    fn description(&self) -> &'static str { "Caches your sent messages so deleted ones can be recovered or resent." }
}

pub struct AutoAfkPlugin;
impl AutoAfkPlugin {
    pub fn status_for_idle_secs(idle_secs: u64, cfg: &DarkcordConfig) -> Option<&'static str> {
        let threshold = cfg.get_usize("autoAFK", "idleMinutes", 10) as u64 * 60;
        (idle_secs >= threshold).then_some("invisible")
    }
}
impl DarkcordPlugin for AutoAfkPlugin {
    fn id(&self) -> &'static str { "autoAFK" }
    fn name(&self) -> &'static str { "AutoAFK" }
    fn description(&self) -> &'static str { "Signals invisible/offline status after a configurable idle timeout." }
}

pub struct AutoModBypassPlugin;
impl AutoModBypassPlugin {
    pub fn insert_zwsp(content: &str) -> String {
        content
            .chars()
            .flat_map(|c| {
                if c.is_ascii_alphanumeric() {
                    vec![c, '\u{200B}']
                } else {
                    vec![c]
                }
            })
            .collect()
    }
}
impl DarkcordPlugin for AutoModBypassPlugin {
    fn id(&self) -> &'static str { "autoModBypass" }
    fn name(&self) -> &'static str { "AutoModBypass" }
    fn description(&self) -> &'static str { "Applies optional text styling transforms before sending." }
    fn on_before_send(&self, _channel: u64, content: String, cfg: &DarkcordConfig) -> String {
        if cfg.get_bool(self.id(), "enabledTransform", false) {
            Self::insert_zwsp(&content)
        } else {
            content
        }
    }
}

pub struct DetectBlockPlugin;
impl DetectBlockPlugin {
    pub fn is_suspected(user_id: u64, cfg: &DarkcordConfig) -> bool {
        let uid = user_id.to_string();
        cfg.get_string_list("detectBlock", "flagged").iter().any(|s| s == &uid)
    }
}
impl DarkcordPlugin for DetectBlockPlugin {
    fn id(&self) -> &'static str { "detectBlock" }
    fn name(&self) -> &'static str { "DetectBlock" }
    fn description(&self) -> &'static str { "Tracks suspected blockers and warns when they join shared voice/group spaces." }
}

pub struct SmartPingFiltersPlugin;
impl DarkcordPlugin for SmartPingFiltersPlugin {
    fn id(&self) -> &'static str { "smartPingFilters" }
    fn name(&self) -> &'static str { "SmartPingFilters" }
    fn description(&self) -> &'static str { "Filters incoming messages by keyword or user allow/block rules." }
    fn on_message_received(&self, channel: u64, author: u64, content: &str, cfg: &DarkcordConfig) -> Option<PluginNotification> {
        let lower = content.to_ascii_lowercase();
        let keywords = cfg.get_string_list(self.id(), "keywords");
        let matched = keywords.iter().find(|k| !k.is_empty() && lower.contains(&k.to_ascii_lowercase()))?;
        Some(PluginNotification {
            plugin: self.id(),
            title: format!("SmartPing match ({matched}) in {channel}"),
            body: format!("From {author}: {}", content.chars().take(120).collect::<String>()),
        })
    }
}

pub struct StatusCyclerPlugin;
impl StatusCyclerPlugin {
    pub fn status_at_tick(tick: usize, cfg: &DarkcordConfig) -> Option<String> {
        let list = cfg.get_string_list("statusCycler", "statuses");
        if list.is_empty() {
            None
        } else {
            Some(list[tick % list.len()].clone())
        }
    }
}
impl DarkcordPlugin for StatusCyclerPlugin {
    fn id(&self) -> &'static str { "statusCycler" }
    fn name(&self) -> &'static str { "StatusCycler" }
    fn description(&self) -> &'static str { "Rotates custom status messages on a configured interval." }
}

pub struct StaffDetectorPlugin;
impl StaffDetectorPlugin {
    pub fn is_staff(user_id: u64, cfg: &DarkcordConfig) -> bool {
        let uid = user_id.to_string();
        cfg.get_string_list("staffDetector", "staffIds").iter().any(|s| s == &uid)
    }
}
impl DarkcordPlugin for StaffDetectorPlugin {
    fn id(&self) -> &'static str { "staffDetector" }
    fn name(&self) -> &'static str { "StaffDetector" }
    fn description(&self) -> &'static str { "Alerts when configured staff user IDs enter or leave your voice channel." }
}

pub struct ScreenShareAlertPlugin;
impl ScreenShareAlertPlugin {
    pub fn alert(user_id: u64, channel_id: u64) -> PluginNotification {
        PluginNotification {
            plugin: "screenShareAlert",
            title: "Screen Share Started".to_string(),
            body: format!("User {user_id} started sharing in channel {channel_id}."),
        }
    }
}
impl DarkcordPlugin for ScreenShareAlertPlugin {
    fn id(&self) -> &'static str { "screenShareAlert" }
    fn name(&self) -> &'static str { "ScreenShareAlert" }
    fn description(&self) -> &'static str { "Emits alerts when someone starts screen sharing in voice." }
}

pub struct SelfDestructPlugin;
impl SelfDestructPlugin {
    pub const DELAY_MARKERS: &'static [f64] = &[0.5, 1.0, 2.0, 3.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0];

    pub fn effective_delay_secs(cfg: &DarkcordConfig) -> f64 {
        let custom = cfg.get_str("selfDestruct", "customDelay", "");
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            if let Ok(parsed) = trimmed.parse::<f64>() {
                if parsed.is_finite() && parsed > 0.0 {
                    return parsed.max(0.1);
                }
            }
        }
        if let Some(v) = cfg.get_value("selfDestruct", "delay") {
            if let Some(n) = v.as_f64() {
                if n.is_finite() && n > 0.0 {
                    return n.max(0.5);
                }
            }
        }
        (cfg.get_usize("selfDestruct", "delaySecs", 30) as f64).max(0.5)
    }

    pub fn delay_seconds(cfg: &DarkcordConfig) -> usize {
        Self::effective_delay_secs(cfg).ceil().max(1.0) as usize
    }
}
impl DarkcordPlugin for SelfDestructPlugin {
    fn id(&self) -> &'static str { "selfDestruct" }
    fn name(&self) -> &'static str { "SelfDestruct" }
    fn description(&self) -> &'static str { "Tracks auto-delete timer settings (0.5s-600s slider + custom delay) for self-destructing messages." }
}

pub struct LastSeenPlugin;
impl LastSeenPlugin {
    pub fn record(user_id: u64, unix_ts: i64) {
        LAST_SEEN.lock().insert(user_id, unix_ts);
    }
    pub fn get(user_id: u64) -> Option<i64> {
        LAST_SEEN.lock().get(&user_id).copied()
    }
}
impl DarkcordPlugin for LastSeenPlugin {
    fn id(&self) -> &'static str { "lastSeen" }
    fn name(&self) -> &'static str { "LastSeen" }
    fn description(&self) -> &'static str { "Records the last timestamp each user was observed online." }
}

pub struct FastPingPlugin;
impl DarkcordPlugin for FastPingPlugin {
    fn id(&self) -> &'static str { "fastPing" }
    fn name(&self) -> &'static str { "FastPing" }
    fn description(&self) -> &'static str { "Converts bare 17-20 digit user IDs into <@id> mentions before send." }
    fn on_before_send(&self, _channel: u64, content: String, _cfg: &DarkcordConfig) -> String {
        let trimmed = content.trim();
        if RAW_USER_ID_RE.is_match(trimmed) {
            format!("<@{trimmed}>")
        } else {
            content
        }
    }
}

pub const NITRO_UPSELL_ACTIONS: &[&str] = &[
    "PREMIUM_GUILD_SUBSCRIPTION_MODAL_SHOW",
    "GUILD_SUBSCRIPTION_POPOUT_SHOW",
    "NITRO_GIFT_CODE_RESOLVED",
    "PREMIUM_GIFT_CODE_MODAL_SHOW",
    "SHOW_PREMIUM_UPSELL_MODAL",
    "PREMIUM_UPSELL_MODAL_SHOW",
    "GUILD_ROLE_SUBSCRIPTION_PURCHASE_MODAL_SHOW",
    "PREMIUM_TRIAL_OFFER_MODAL_SHOW",
];

static NITRO_UPSELL_BLOCKED: LazyLock<Mutex<u64>> = LazyLock::new(|| Mutex::new(0));

pub struct NoNitroUpsellPlugin;
impl NoNitroUpsellPlugin {
    pub fn blocked_actions() -> &'static [&'static str] {
        NITRO_UPSELL_ACTIONS
    }

    pub fn should_block_action(action: &str, cfg: &DarkcordConfig) -> bool {
        if !cfg.is_enabled("noNitroUpsell") {
            return false;
        }
        let blocked = NITRO_UPSELL_ACTIONS.iter().any(|a| *a == action);
        if blocked {
            *NITRO_UPSELL_BLOCKED.lock() += 1;
        }
        blocked
    }

    pub fn blocked_count() -> u64 {
        *NITRO_UPSELL_BLOCKED.lock()
    }
}
impl DarkcordPlugin for NoNitroUpsellPlugin {
    fn id(&self) -> &'static str { "noNitroUpsell" }
    fn name(&self) -> &'static str { "NoNitroUpsell" }
    fn description(&self) -> &'static str { "Automatically blocks Nitro upsell/gift popups that Discord keeps showing." }
}

pub struct ShowIdPlugin;
impl ShowIdPlugin {
    pub fn format_id(id: u64) -> String {
        id.to_string()
    }
}
impl DarkcordPlugin for ShowIdPlugin {
    fn id(&self) -> &'static str { "showID" }
    fn name(&self) -> &'static str { "ShowID" }
    fn description(&self) -> &'static str { "Formats user/channel/guild snowflake IDs for profile inspection." }
}

pub struct AutoMutePlugin;
impl AutoMutePlugin {
    pub fn should_mute(user_id: u64, cfg: &DarkcordConfig) -> bool {
        let uid = user_id.to_string();
        cfg.get_string_list("autoMute", "users").iter().any(|s| s == &uid)
    }
}
impl DarkcordPlugin for AutoMutePlugin {
    fn id(&self) -> &'static str { "autoMute" }
    fn name(&self) -> &'static str { "AutoMute" }
    fn description(&self) -> &'static str { "Tracks users to automatically server-mute when they unmute." }
}

pub struct AutoDecoPlugin;
impl AutoDecoPlugin {
    pub fn should_disconnect(user_id: u64, cfg: &DarkcordConfig) -> bool {
        let uid = user_id.to_string();
        cfg.get_string_list("autoDeco", "users").iter().any(|s| s == &uid)
    }
}
impl DarkcordPlugin for AutoDecoPlugin {
    fn id(&self) -> &'static str { "autoDeco" }
    fn name(&self) -> &'static str { "AutoDeco" }
    fn description(&self) -> &'static str { "Tracks users to automatically disconnect on voice join." }
}

pub struct StalkerPlugin;
impl DarkcordPlugin for StalkerPlugin {
    fn id(&self) -> &'static str { "stalker" }
    fn name(&self) -> &'static str { "Stalker" }
    fn description(&self) -> &'static str { "Emits notifications whenever watched users send messages." }
    fn on_message_received(&self, channel: u64, author: u64, content: &str, cfg: &DarkcordConfig) -> Option<PluginNotification> {
        let uid = author.to_string();
        if cfg.get_string_list(self.id(), "users").iter().any(|s| s == &uid) {
            Some(PluginNotification {
                plugin: self.id(),
                title: format!("Watched user {author} active in {channel}"),
                body: content.chars().take(120).collect(),
            })
        } else {
            None
        }
    }
}

pub struct TypingFriendsPlugin;
impl TypingFriendsPlugin {
    pub fn set_typing(channel_id: u64, user_id: u64, active: bool) {
        let mut set = TYPING_FRIENDS.lock();
        if active {
            set.insert((channel_id, user_id));
        } else {
            set.remove(&(channel_id, user_id));
        }
    }
    pub fn list() -> Vec<(u64, u64)> {
        TYPING_FRIENDS.lock().iter().copied().collect()
    }
}
impl DarkcordPlugin for TypingFriendsPlugin {
    fn id(&self) -> &'static str { "typingFriends" }
    fn name(&self) -> &'static str { "TypingFriends" }
    fn description(&self) -> &'static str { "Tracks friends currently typing across channels." }
}

pub struct VoiceChannelSearchPlugin;
impl VoiceChannelSearchPlugin {
    pub fn filter_channels<'a>(channels: &'a [(u64, String)], query: &str) -> Vec<&'a (u64, String)> {
        let q = query.trim().to_ascii_lowercase();
        channels
            .iter()
            .filter(|(_, name)| q.is_empty() || name.to_ascii_lowercase().contains(&q))
            .collect()
    }
}
impl DarkcordPlugin for VoiceChannelSearchPlugin {
    fn id(&self) -> &'static str { "voiceChannelSearch" }
    fn name(&self) -> &'static str { "VoiceChannelSearch" }
    fn description(&self) -> &'static str { "Searches voice channels by name across all joined guilds." }
}

pub struct AntiMoveDecoPlugin;
impl AntiMoveDecoPlugin {
    pub fn locked(cfg: &DarkcordConfig) -> bool {
        cfg.is_enabled("antiMoveDeco")
    }
}
impl DarkcordPlugin for AntiMoveDecoPlugin {
    fn id(&self) -> &'static str { "antiMoveDeco" }
    fn name(&self) -> &'static str { "AntiMoveDeco" }
    fn description(&self) -> &'static str { "Flags voice session lock state to prevent unwanted moves or disconnects." }
}

pub struct AutoUnmutePlugin;
impl AutoUnmutePlugin {
    pub fn should_unmute(cfg: &DarkcordConfig) -> bool {
        cfg.is_enabled("autoUnmute")
    }
}
impl DarkcordPlugin for AutoUnmutePlugin {
    fn id(&self) -> &'static str { "autoUnmute" }
    fn name(&self) -> &'static str { "AutoUnmute" }
    fn description(&self) -> &'static str { "Flags automatic self-unmute/undeafen when permissions allow." }
}

pub fn darko_plugins() -> Vec<Box<dyn DarkcordPlugin>> {
    vec![
        Box::new(DarkosLinkCheckerPlugin),
        Box::new(ZeroWidthSanitizerPlugin),
        Box::new(AbbreviationPlugin),
        Box::new(AntiNicknamePlugin),
        Box::new(AntiDeleteMessagePlugin),
        Box::new(AutoAfkPlugin),
        Box::new(AutoModBypassPlugin),
        Box::new(DetectBlockPlugin),
        Box::new(SmartPingFiltersPlugin),
        Box::new(StatusCyclerPlugin),
        Box::new(StaffDetectorPlugin),
        Box::new(ScreenShareAlertPlugin),
        Box::new(SelfDestructPlugin),
        Box::new(LastSeenPlugin),
        Box::new(FastPingPlugin),
        Box::new(NoNitroUpsellPlugin),
        Box::new(ShowIdPlugin),
        Box::new(AutoMutePlugin),
        Box::new(AutoDecoPlugin),
        Box::new(StalkerPlugin),
        Box::new(TypingFriendsPlugin),
        Box::new(VoiceChannelSearchPlugin),
        Box::new(AntiMoveDecoPlugin),
        Box::new(AutoUnmutePlugin),
    ]
}
