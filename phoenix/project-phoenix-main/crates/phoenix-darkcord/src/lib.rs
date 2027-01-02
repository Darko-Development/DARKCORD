pub mod config;
pub mod log;
pub mod manifest;
pub mod plugins;
pub mod settings_view;

use std::path::PathBuf;
use std::sync::LazyLock;

use parking_lot::RwLock;

pub use config::DarkcordConfig;
pub use manifest::{DARKCORD_PLUGIN_CATALOG, PluginManifestEntry, PluginStatus};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginNotification {
    pub plugin: &'static str,
    pub title: String,
    pub body: String,
}

pub trait DarkcordPlugin: Send + Sync {
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;
    fn description(&self) -> &'static str;

    fn on_before_send(&self, _channel: u64, content: String, _cfg: &DarkcordConfig) -> String {
        content
    }

    fn on_before_edit(&self, _channel: u64, _msg: u64, content: String, _cfg: &DarkcordConfig) -> String {
        content
    }

    fn split_message(&self, content: &str, _cfg: &DarkcordConfig) -> Vec<String> {
        vec![content.to_string()]
    }

    fn suppress_typing(&self, _cfg: &DarkcordConfig) -> bool {
        false
    }

    fn transform_channel_name(&self, name: &str, _cfg: &DarkcordConfig) -> String {
        name.to_string()
    }

    fn on_message_received(
        &self,
        _channel: u64,
        _author: u64,
        _content: &str,
        _cfg: &DarkcordConfig,
    ) -> Option<PluginNotification> {
        None
    }
}

pub struct DarkcordHost {
    config_path: PathBuf,
    config: DarkcordConfig,
    plugins: Vec<Box<dyn DarkcordPlugin>>,
}

impl DarkcordHost {
    pub fn new(config_path: PathBuf) -> Self {
        let config = DarkcordConfig::load(&config_path);
        let plugins = plugins::builtin_plugins();
        tracing::info!(
            ported = plugins.len(),
            catalog = DARKCORD_PLUGIN_CATALOG.len(),
            "phoenix-darkcord initialized"
        );
        Self {
            config_path,
            config,
            plugins,
        }
    }

    pub fn config(&self) -> &DarkcordConfig {
        &self.config
    }

    pub fn config_mut(&mut self) -> &mut DarkcordConfig {
        &mut self.config
    }

    pub fn save_config(&self) -> std::io::Result<()> {
        self.config.save(&self.config_path)
    }

    pub fn plugins(&self) -> &[Box<dyn DarkcordPlugin>] {
        &self.plugins
    }

    pub fn set_enabled(&mut self, id: &str, enabled: bool) {
        self.config.set_enabled(id, enabled);
    }

    pub fn suppress_typing(&self) -> bool {
        let suppressed = self.plugins
            .iter()
            .filter(|p| self.config.is_enabled(p.id()))
            .any(|p| p.suppress_typing(&self.config));
        if suppressed {
            log::plugin("silentTyping", "suppressed outbound typing indicator");
        }
        suppressed
    }

    pub fn on_before_send(&self, channel: u64, mut content: String) -> Vec<String> {
        for plugin in &self.plugins {
            if self.config.is_enabled(plugin.id()) {
                let before = content.clone();
                content = plugin.on_before_send(channel, content, &self.config);
                if content != before {
                    log::plugin(plugin.id(), format!("send transform in {channel}: {before} -> {content}"));
                }
            }
        }
        let mut chunks = vec![content];
        for plugin in &self.plugins {
            if self.config.is_enabled(plugin.id()) {
                let mut next = Vec::new();
                for part in chunks {
                    next.extend(plugin.split_message(&part, &self.config));
                }
                chunks = next;
            }
        }
        chunks
    }

    pub fn on_before_edit(&self, channel: u64, msg: u64, mut content: String) -> String {
        for plugin in &self.plugins {
            if self.config.is_enabled(plugin.id()) {
                let before = content.clone();
                content = plugin.on_before_edit(channel, msg, content, &self.config);
                if content != before {
                    log::plugin(plugin.id(), format!("edit transform in {channel} (msg {msg}): {before} -> {content}"));
                }
            }
        }
        content
    }

    pub fn transform_channel_name(&self, name: &str) -> String {
        let mut out = name.to_string();
        for plugin in &self.plugins {
            if self.config.is_enabled(plugin.id()) {
                out = plugin.transform_channel_name(&out, &self.config);
            }
        }
        out
    }

    pub fn on_message_received(
        &self,
        channel: u64,
        author: u64,
        content: &str,
    ) -> Vec<PluginNotification> {
        // Cache incoming messages so antiDeleteMessage / messageLoggerEnhanced have originals
        let mut alerts: Vec<PluginNotification> = self.plugins
            .iter()
            .filter(|p| self.config.is_enabled(p.id()))
            .filter_map(|p| p.on_message_received(channel, author, content, &self.config))
            .collect();
        if self.config.is_enabled("FakeDeafenMute")
            && self.config.get_bool("FakeDeafenMute", "enableMusicNotifications", false)
            && music_notif_enabled(&self.config, author)
        {
            let url = music_notif_url(&self.config, author);
            if !url.is_empty() {
                log::plugin("FakeDeafenMute", format!("Music notification triggered for user={author} ch={channel} url={url}"));
                play_music_url(&url, "FakeDeafenMute");
                alerts.push(PluginNotification {
                    plugin: "FakeDeafenMute",
                    title: format!("Music Notification ({author})"),
                    body: format!("Playing configured alert audio: {url}"),
                });
            }
        }
        for alert in &alerts {
            log::alert(alert.plugin, format!("{} — {}", alert.title, alert.body));
        }
        alerts
    }
}

static GLOBAL: LazyLock<RwLock<DarkcordHost>> = LazyLock::new(|| {
    RwLock::new(DarkcordHost::new(DarkcordConfig::default_path()))
});

pub fn host() -> &'static RwLock<DarkcordHost> {
    &GLOBAL
}

pub fn suppress_typing() -> bool {
    GLOBAL.read().suppress_typing()
}

pub fn on_before_send(channel: u64, content: String) -> Vec<String> {
    GLOBAL.read().on_before_send(channel, content)
}

pub fn on_before_edit(channel: u64, msg: u64, content: String) -> String {
    GLOBAL.read().on_before_edit(channel, msg, content)
}

pub fn transform_channel_name(name: &str) -> String {
    GLOBAL.read().transform_channel_name(name)
}

pub fn on_message_received(channel: u64, author: u64, content: &str) -> Vec<PluginNotification> {
    GLOBAL.read().on_message_received(channel, author, content)
}



pub fn on_message_cached(channel: u64, msg_id: u64, author: u64, content: &str) {
    plugins::darko::AntiDeleteMessagePlugin::cache_sent(channel, msg_id, content.to_string());
    plugins::extra::LastActivePlugin::record(channel, author, msg_id);
    if GLOBAL.read().config().is_enabled("iRememberYou") {
        plugins::wave2_batch2::IRememberYouPlugin::remember(author, format!("msg in {channel}"));
    }
}

pub fn on_message_updated(channel: u64, msg_id: u64, new_content: &str) {
    if let Some((_, prev)) = plugins::darko::AntiDeleteMessagePlugin::recall_deleted(msg_id) {
        if prev != new_content {
            plugins::hooks::MessageLoggerEnhancedPlugin::record_edit(
                channel,
                msg_id,
                prev.clone(),
                new_content.to_string(),
            );
            log::plugin(
                "messageLoggerEnhanced",
                format!("edit in {channel} (msg {msg_id}): {prev} -> {new_content}"),
            );
            let g = GLOBAL.read();
            let c = g.config();
            if c.is_enabled("silentEdit") && !c.get_bool("silentEdit", "suppressNotifications", false) {
                log::plugin("silentEdit", format!("tracked silent edit in ch={channel} msg={msg_id}"));
            }
        }
    }
    plugins::darko::AntiDeleteMessagePlugin::cache_sent(channel, msg_id, new_content.to_string());
}

pub fn on_message_delete(_channel: u64, msg_id: u64) -> Option<(u64, String)> {
    let recalled = plugins::darko::AntiDeleteMessagePlugin::recall_deleted(msg_id)?;
    let cfg_guard = GLOBAL.read();
    let cfg = cfg_guard.config();
    if cfg.is_enabled("silentDelete") && !cfg.get_bool("silentDelete", "suppressNotifications", false) {
        log::plugin("silentDelete", format!("tracked silent delete msg={msg_id} ch={}", recalled.0));
    }
    if cfg.is_enabled("antiDeleteMessage") || (cfg.is_enabled("messageLoggerEnhanced") && cfg.get_bool("messageLoggerEnhanced", "saveMessages", true)) {
        log::alert(
            "antiDeleteMessage",
            format!("Deleted msg {msg_id} in channel {}: {}", recalled.0, recalled.1),
        );
        return Some(recalled);
    }
    None
}


/// Fires when a message is successfully sent so tracking plugins record it.
pub fn on_message_sent(channel: u64, msg_id: u64, content: &str) {
    let host = GLOBAL.read();
    let cfg = host.config();
    if cfg.is_enabled("sendTrail") {
        let preview: String = content.chars().take(80).collect();
        plugins::wave2_batch2::SendTrailPlugin::record(channel, msg_id, preview.clone());
        log::plugin("sendTrail", format!("sent msg {msg_id} in {channel}: {preview}"));
    }
    if cfg.is_enabled("streaks") {
        let day = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() / 86_400)
            .unwrap_or(0);
        let streak = plugins::wave2_batch2::StreaksPlugin::record_dm(channel, day);
        log::plugin("streaks", format!("channel {channel} streak={streak}d"));
    }
    if cfg.is_enabled("frequentQuickSwitcher") {
        plugins::wave2_batch4::FrequentQuickSwitcherPlugin::record_visit(channel);
    }
    if cfg.is_enabled("selfDestruct") && cfg.get_bool("selfDestruct", "active", false) {
        let secs = plugins::darko::SelfDestructPlugin::effective_delay_secs(cfg);
        log::plugin("selfDestruct", format!("armed msg={msg_id} in ch={channel} delay={secs}s"));
    }
}

/// Fires on `AppEvent::VoiceStateUpdate`.
pub fn on_voice_state_update(guild: Option<u64>, channel: Option<u64>, user: u64, own: bool) {
    let host = GLOBAL.read();
    let cfg = host.config();
    let event = match channel {
        Some(ch) => format!("joined voice ch={ch} guild={guild:?} own={own}"),
        None => format!("left voice guild={guild:?} own={own}"),
    };
    if cfg.is_enabled("voiceChannelLog") {
        if let Some(ch) = channel {
            plugins::wave2_batch2::VoiceChannelLogPlugin::log_event(ch, user, "join");
        } else {
            plugins::wave2_batch2::VoiceChannelLogPlugin::log_event(0, user, "leave");
        }
    }
    if cfg.is_enabled("voiceJoinMessages") || cfg.is_enabled("vcNarrator") {
        log::plugin("voiceJoinMessages", format!("user={user} {event}"));
    }
    if own && cfg.is_enabled("statusWhileActive.desktop") {
        if let Some(st) = plugins::StatusWhileActivePlugin::desired_status(channel.is_some(), cfg) {
            log::plugin("statusWhileActive.desktop", format!("suggested status while in voice: {st}"));
        }
    }
    if own && cfg.is_enabled("voiceStats") {
        if let Some(ch) = channel {
            let total = plugins::wave2_batch2::VoiceStatsPlugin::add_seconds(ch, 1);
            log::plugin("voiceStats", format!("ch={ch} tracked={}", plugins::wave2_batch2::VoiceStatsPlugin::format_duration(total)));
        }
    }
    if own && cfg.is_enabled("callTimer") {
        if let Some(ch) = channel {
            plugins::hooks::CallTimerPlugin::mark_joined(ch);
            let elapsed = plugins::hooks::CallTimerPlugin::format_elapsed(ch).unwrap_or_else(|| "00:00".to_string());
            log::plugin("callTimer", format!("active in ch={ch} elapsed={elapsed}"));
        } else {
            log::plugin("callTimer", "left voice call");
        }
    }
    if own && cfg.is_enabled("disableCallIdle") {
        log::plugin("disableCallIdle", "keeping active call session awake");
    }
    if !own && cfg.is_enabled("autoMute") && cfg.get_string_list("autoMute", "users").contains(&user.to_string()) {
        log::alert("autoMute", format!("watched user={user} {event} -> auto-mute rule active"));
    }
    if !own && cfg.is_enabled("autoUnmute") && cfg.get_string_list("autoUnmute", "users").contains(&user.to_string()) {
        log::alert("autoUnmute", format!("watched user={user} {event} -> auto-unmute rule active"));
    }
    if !own && cfg.is_enabled("antiMoveDeco") && cfg.get_string_list("antiMoveDeco", "users").contains(&user.to_string()) {
        log::alert("antiMoveDeco", format!("watched user={user} {event} -> anti-move/deco guard active"));
    }
    if cfg.is_enabled("autoDeco") {
        log::plugin("autoDeco", format!("voice deco check: user={user} {event}"));
    }
    if cfg.is_enabled("stalker") && cfg.get_bool("stalker", "logVoiceStateChanges", true) {
        let watched = cfg.get_string_list("stalker", "users");
        if watched.is_empty() || watched.contains(&user.to_string()) {
            let want_join = channel.is_some() && cfg.get_bool("stalker", "notifyCallJoin", true);
            let want_leave = channel.is_none() && cfg.get_bool("stalker", "notifyCallLeave", true);
            if want_join || want_leave {
                log::alert("stalker", format!("user={user} {event}"));
            }
        }
    }
    if cfg.is_enabled("Surveillance") && cfg.get_bool("Surveillance", "logVoice", true) {
        if !own || cfg.get_bool("Surveillance", "trackSelf", false) {
            log::plugin("Surveillance", format!("user={user} {event}"));
        }
    }
}

/// Fires on `AppEvent::TypingStart`.
pub fn on_typing_start(channel: u64, user: u64) {
    let host = GLOBAL.read();
    let cfg = host.config();
    if cfg.is_enabled("typingFriends") || cfg.is_enabled("homeTyping") {
        log::plugin("typingFriends", format!("user={user} started typing in ch={channel}"));
    }
    if cfg.is_enabled("iRememberYou") {
        plugins::wave2_batch2::IRememberYouPlugin::remember(user, format!("typed in {channel}"));
    }
}

/// Fires on `AppEvent::PresenceUpdate`.
pub fn on_presence_update(user: u64, status: &str) {
    let host = GLOBAL.read();
    let cfg = host.config();
    if cfg.is_enabled("lastSeen") || cfg.is_enabled("stalker") {
        log::plugin("lastSeen", format!("user={user} presence -> {status}"));
    }
    if cfg.is_enabled("Surveillance") && cfg.get_bool("Surveillance", "logStatus", true) {
        log::plugin("Surveillance", format!("user={user} presence -> {status}"));
    }
    if cfg.is_enabled("detectBlock") {
        log::plugin("detectBlock", format!("user={user} presence -> {status}"));
    }
}

/// Evaluates an outbound URL click across link-related DARKCORD plugins.
/// Returns `(rewritten_url, force_warning_modal, skip_trust_prompt)`.
pub fn on_link_open(url: &str) -> (String, bool, bool) {
    let host = GLOBAL.read();
    let cfg = host.config();
    let mut out = url.to_string();
    let mut force_warn = false;

    if cfg.is_enabled("normalizeMessageLinks") {
        out = plugins::wave2_logic::NormalizeMessageLinksPlugin::normalize(&out);
    }
    if cfg.is_enabled("clearURLs") {
        out = plugins::ClearUrlsPlugin.on_before_send(0, out, cfg);
    }
    if cfg.is_enabled("webCordHardened") && cfg.get_bool("webCordHardened", "stripTrackingParams", true) {
        out = plugins::wave2_logic::WebCordHardenedPlugin::strip_tracking_params(&out);
    }
    if cfg.is_enabled("openInApp") {
        if let Some(native) = plugins::wave2_logic::OpenInAppPlugin::rewrite_to_native_uri(&out) {
            log::plugin("openInApp", format!("rewrote link -> {native}"));
            out = native;
        }
    }
    if cfg.is_enabled("webCordHardened") {
        if plugins::wave2_logic::WebCordHardenedPlugin::is_telemetry_url(&out) {
            log::alert("webCordHardened", format!("Blocked telemetry URL: {out}"));
            force_warn = true;
        }
        if cfg.get_bool("webCordHardened", "blockUnsafeExternalProtocols", true)
            && plugins::wave2_logic::WebCordHardenedPlugin::is_unsafe_protocol(&out)
        {
            log::alert("webCordHardened", format!("Blocked unsafe external protocol: {out}"));
            force_warn = true;
        }
    }
    if cfg.is_enabled("darkosLinkChecker") {
        let check = plugins::darko::check_url(&out);
        if check.is_bad {
            log::alert(
                "darkosLinkChecker",
                format!("Flagged clicked URL {} ({:?}): {}", check.url, check.severity, check.reasons.join(", ")),
            );
            force_warn = true;
        }
    }
    let skip_trust = !force_warn && cfg.is_enabled("alwaysTrust") && plugins::wave2_logic::AlwaysTrustPlugin::should_skip_warning(&out, cfg);
    (out, force_warn, skip_trust)
}

/// Checks whether a message from `author_id` should be hidden.
pub fn should_hide_message(author_id: u64, is_blocked: bool, is_ignored: bool) -> bool {
    let host = GLOBAL.read();
    let cfg = host.config();
    if cfg.is_enabled("noBlockedMessages")
        && plugins::wave2_logic::NoBlockedMessagesPlugin::should_hide(author_id, is_blocked, is_ignored, cfg)
    {
        return true;
    }
    if cfg.is_enabled("silenceUsers") && plugins::wave2_logic::SilenceUsersPlugin::is_silenced(author_id, cfg) {
        log::plugin("silenceUsers", format!("silenced notification from user={author_id}"));
        return false;
    }
    false
}

/// Appends pronouns or custom formatting to a user's displayed name when enabled.
pub fn format_user_display(user_id: u64, name: String) -> String {
    let host = GLOBAL.read();
    let cfg = host.config();
    let mut out = name;
    if cfg.is_enabled("userMessagesPronouns") {
        if let Some(p) = plugins::wave2_batch2::UserMessagesPronounsPlugin::get_pronouns(user_id) {
            out = format!("{out} ({p})");
        }
    }
    if cfg.is_enabled("showID") && cfg.get_bool("showID", "showInChat", true) {
        match cfg.get_str("showID", "format", "[id]").as_str() {
            "(id)" => out = format!("{out} ({user_id})"),
            "• id" => out = format!("{out} • {user_id}"),
            _ => out = format!("{out} [{user_id}]"),
        }
    }
    out
}

/// Returns effective notification volume scalar (0.0..=1.0).
pub fn notification_volume() -> f32 {
    let host = GLOBAL.read();
    let cfg = host.config();
    if cfg.is_enabled("notificationVolume") {
        plugins::wave2_batch2::NotificationVolumePlugin::volume_scalar(cfg)
    } else {
        1.0
    }
}

/// Returns whether outgoing call ring tones should be suppressed.
pub fn suppress_call_ring() -> bool {
    let host = GLOBAL.read();
    plugins::wave2_batch3::SilentCallPlugin::suppress_ring(host.config())
}

pub fn voice_volume_boost() -> f32 {
    let h = host().read();
    if h.config().is_enabled("VolumeBooster") {
        plugins::hooks::VolumeBoosterPlugin::multiplier_pct(h.config()) as f32 / 100.0
    } else {
        1.0
    }
}

pub fn always_animate() -> bool {
    let h = host().read();
    h.config().is_enabled("alwaysAnimate")
}

pub fn disable_cameras() -> bool {
    let h = host().read();
    h.config().is_enabled("disableCameras")
}

pub fn call_timer_elapsed(channel: u64) -> Option<String> {
    if host().read().config().is_enabled("callTimer") {
        plugins::hooks::CallTimerPlugin::format_elapsed(channel)
    } else {
        None
    }
}

pub fn voice_dictation_language() -> Option<String> {
    let h = host().read();
    let cfg = h.config();
    cfg.is_enabled("voiceDictation")
        .then(|| plugins::wave2_batch3::VoiceDictationPlugin::language(cfg))
}

pub fn voice_messages_noise_suppression() -> bool {
    let h = host().read();
    let cfg = h.config();
    cfg.is_enabled("voiceMessages")
        && plugins::wave2_batch3::VoiceMessagesPlugin::noise_suppression(cfg)
}

pub fn recent_edits(limit: usize) -> Vec<plugins::hooks::EditHistoryEntry> {
    plugins::hooks::MessageLoggerEnhancedPlugin::recent_edits(limit)
}

pub fn send_trail() -> Vec<(u64, u64, String)> {
    plugins::wave2_batch2::SendTrailPlugin::snapshot().into_iter().rev().collect()
}

pub fn format_window_title(base: &str) -> String {
    let host = GLOBAL.read();
    let cfg = host.config();
    if cfg.is_enabled("title") {
        plugins::wave2_logic::TitlePlugin::format_window_title(base, cfg)
    } else {
        base.to_string()
    }
}

pub fn toggle_star(plugin_id: &str) -> bool {
    plugins::wave2_batch2::PluginStarsPlugin::toggle(plugin_id)
}

pub fn is_starred(plugin_id: &str) -> bool {
    plugins::wave2_batch2::PluginStarsPlugin::is_starred(plugin_id)
}

pub fn check_url(url: &str) -> plugins::darko::LinkCheckResult {
    plugins::darko::check_url(url)
}

pub use plugins::darko::LinkSeverity;

pub fn scan_all_message_links(content: &str) -> Vec<plugins::darko::LinkCheckResult> {
    plugins::darko::scan_all_message_links(content)
}

pub fn check_message_links(content: &str) -> Vec<plugins::darko::LinkCheckResult> {
    plugins::darko::check_message_links(content)
}


/// Runs live checks against core DARKCORD plugins and logs exact before/after
/// outputs into the in-app DARKCORD Logs & Console panel.
pub fn run_self_test() {
    let host = GLOBAL.read();
    let sample_url = "https://example.com/item?utm_source=discord&fbclid=123&keep=ok";
    let cleaned = host.on_before_send(0, sample_url.to_string());
    log::plugin("self-test:clearURLs", format!("{sample_url} -> {}", cleaned.join(" | ")));

    let link_bad = check_url("https://grabify.link/test123");
    log::alert(
        "self-test:darkosLinkChecker",
        format!("{} => {:?} ({})", link_bad.url, link_bad.severity, link_bad.reasons.join(", ")),
    );

    let zw = plugins::darko::ZeroWidthSanitizerPlugin::strip("he\u{200B}llo\u{FEFF}!");
    log::plugin("self-test:zeroWidthSanitizer", format!("stripped zero-width chars -> {zw}"));

    let cfg = host.config();
    let boosted = plugins::hooks::VolumeBoosterPlugin::apply_gain(0.4, cfg);
    log::plugin("self-test:VolumeBooster", format!("0.40 sample -> {boosted:.2}"));

    log::info(
        "self-test",
        format!(
            "Checked {} loaded plugins (config: {})",
            host.plugins().len(),
            DarkcordConfig::default_path().display()
        ),
    );
}


/// Tests every loaded DARKCORD plugin (hook calls + targeted functional checks)
/// and returns a plain-text diagnostic report suitable for copying to clipboard.
///
/// Note: `std::panic::catch_unwind` catches unwinding panics in `cargo test` and
/// dev profiles; in `[profile.release]`, `panic = "abort"` terminates on panic.
pub fn run_full_plugin_diagnostics() -> String {
    use std::collections::HashSet;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    let host = GLOBAL.read();
    let cfg = host.config();
    let mut passed: usize = 0;
    let mut failed: usize = 0;
    let mut panicked: usize = 0;
    let mut failures: Vec<String> = Vec::new();
    let mut seen_ids: HashSet<&'static str> = HashSet::new();

    // 1. Targeted functional checks
    let mut check = |name: &str, f: Box<dyn FnOnce() -> Result<(), String>>| {
        match catch_unwind(AssertUnwindSafe(f)) {
            Ok(Ok(())) => passed += 1,
            Ok(Err(err)) => {
                failed += 1;
                let msg = format!("FAIL [check:{name}] {err}");
                log::alert("diag", msg.clone());
                failures.push(msg);
            }
            Err(_) => {
                panicked += 1;
                let msg = format!("PANIC [check:{name}] unwound panic during self-check");
                log::alert("diag", msg.clone());
                failures.push(msg);
            }
        }
    };

    check("clearURLs", Box::new(|| {
        let safe = DarkcordConfig::with_safe_defaults();
        let out = plugins::ClearUrlsPlugin.on_before_send(
            1,
            "https://example.com/a?utm_source=x&keep=1&fbclid=2".to_string(),
            &safe,
        );
        if out == "https://example.com/a?keep=1" { Ok(()) } else { Err(format!("got {out}")) }
    }));

    check("darkosLinkChecker", Box::new(|| {
        let bad = check_url("https://grabify.link/test123");
        let good = check_url("https://discord.com/channels/@me");
        if bad.is_bad && !good.is_bad { Ok(()) } else { Err(format!("bad={} good={}", bad.is_bad, good.is_bad)) }
    }));

    check("zeroWidthSanitizer", Box::new(|| {
        let out = plugins::darko::ZeroWidthSanitizerPlugin::strip("a\u{200B}b\u{FEFF}c");
        if out == "abc" { Ok(()) } else { Err(format!("got {out:?}")) }
    }));

    check("unindent", Box::new(|| {
        let safe = DarkcordConfig::with_safe_defaults();
        let out = plugins::UnindentPlugin.on_before_send(
            1,
            "```rs\n    let x = 1;\n    let y = 2;\n```".to_string(),
            &safe,
        );
        if out == "```rs\nlet x = 1;\nlet y = 2;\n```" { Ok(()) } else { Err(format!("got {out:?}")) }
    }));

    check("splitLargeMessages", Box::new(|| {
        let mut c = DarkcordConfig::with_safe_defaults();
        c.set_value("splitLargeMessages", "maxChars", serde_json::json!(120));
        let chunks = plugins::SplitLargeMessagesPlugin.split_message(&vec!["word"; 60].join(" "), &c);
        if chunks.len() >= 3 && chunks.iter().all(|s| s.chars().count() <= 120) {
            Ok(())
        } else {
            Err(format!("chunks={}", chunks.len()))
        }
    }));

    check("invisibleChat.desktop", Box::new(|| {
        let enc = plugins::extra::InvisibleChatPlugin::encode_with_key("hello", "k");
        let dec = plugins::extra::InvisibleChatPlugin::decode_with_key(&enc, "k");
        if dec.as_deref() == Some("hello") { Ok(()) } else { Err(format!("got {dec:?}")) }
    }));

    check("tidalEmbeds+songLink", Box::new(|| {
        let safe = DarkcordConfig::with_safe_defaults();
        let t = plugins::extra::TidalEmbedsPlugin.on_before_send(1, "https://tidal.com/browse/track/99".to_string(), &safe);
        let sl = plugins::extra::SongLinkPlugin::convert_url("https://open.spotify.com/track/abc");
        if t == "https://embed.tidal.com/tracks/99" && sl.is_some() { Ok(()) } else { Err(format!("t={t} sl={sl:?}")) }
    }));

    check("baseDecoder", Box::new(|| {
        let dec = plugins::wave2_logic::BaseDecoderPlugin::decode_base64("SEVMTE8=");
        if dec.as_deref() == Some("HELLO") { Ok(()) } else { Err(format!("got {dec:?}")) }
    }));

    check("normalizeMessageLinks", Box::new(|| {
        let out = plugins::wave2_logic::NormalizeMessageLinksPlugin::normalize("https://canary.discord.com/channels/1/2/3");
        if out == "https://discord.com/channels/1/2/3" { Ok(()) } else { Err(format!("got {out}")) }
    }));

    check("sendTimestamps+dontRound", Box::new(|| {
        let ts = plugins::wave2_logic::SendTimestampsPlugin::format_discord_timestamp(1_700_000_000, 'R');
        let fl = plugins::wave2_logic::DontRoundMyTimestampsPlugin::format_relative_floor(365 * 86_400 * 7 + 200 * 86_400);
        if ts == "<t:1700000000:R>" && fl == "7y" { Ok(()) } else { Err(format!("ts={ts} fl={fl}")) }
    }));

    check("betterTimeMention", Box::new(|| {
        let s = plugins::wave2_logic::BetterTimeMentionPlugin::parse_duration_secs("2 hours");
        if s == Some(7200) { Ok(()) } else { Err(format!("got {s:?}")) }
    }));

    check("reverseImageSearch+privateSearch", Box::new(|| {
        let img = plugins::wave2_logic::ReverseImageSearchPlugin::build_search_url("https://a.com/x.png", "tineye");
        let sr = plugins::wave2_logic::PrivateSearchEnginePlugin::search_url("rust gpui", &DarkcordConfig::with_safe_defaults());
        if img.contains("tineye.com") && sr.contains("duckduckgo.com") { Ok(()) } else { Err(format!("img={img} sr={sr}")) }
    }));

    check("webCordHardened", Box::new(|| {
        let blocked = plugins::wave2_logic::WebCordHardenedPlugin::is_telemetry_url("https://discord.com/api/v9/science");
        let clean = plugins::wave2_logic::WebCordHardenedPlugin::is_telemetry_url("https://discord.com/api/v9/channels/1/messages");
        if blocked && !clean { Ok(()) } else { Err(format!("blocked={blocked} clean={clean}")) }
    }));


    check("sedEnhanced", Box::new(|| {
        let out = plugins::wave2_batch2::SedEnhancedPlugin::apply_sed("s/foo/bar/g", "foo baz foo");
        if out.as_deref() == Some("bar baz bar") { Ok(()) } else { Err(format!("got {out:?}")) }
    }));

    check("messageLatency+Burst", Box::new(|| {
        let safe = DarkcordConfig::with_safe_defaults();
        let slow = plugins::wave2_batch2::MessageLatencyPlugin::is_slow(1000, 4000, &safe);
        let burst = plugins::wave2_batch2::MessageBurstPlugin::is_same_burst(100, 200, &safe);
        if slow == Some(3000) && burst { Ok(()) } else { Err(format!("slow={slow:?} burst={burst}")) }
    }));

    check("streaks+voiceStats", Box::new(|| {
        plugins::wave2_batch2::StreaksPlugin::reset_user(999001);
        let s1 = plugins::wave2_batch2::StreaksPlugin::record_dm(999001, 10);
        let s2 = plugins::wave2_batch2::StreaksPlugin::record_dm(999001, 11);
        plugins::wave2_batch2::StreaksPlugin::reset_user(999001);
        let dur = plugins::wave2_batch2::VoiceStatsPlugin::format_duration(3725);
        if s1 == 1 && s2 == 2 && dur == "1h 2m 5s" { Ok(()) } else { Err(format!("s1={s1} s2={s2} dur={dur}")) }
    }));

    check("copyHelpers+viewRaw", Box::new(|| {
        let m = plugins::wave2_batch2::CopyUserMentionPlugin::format_mention(42);
        let u = plugins::wave2_batch2::CopyUserUrlsPlugin::profile_url(42);
        let j = plugins::wave2_batch2::ViewRawPlugin::format_message_json(1, 2, 3, "hi");
        if m == "<@42>" && u == "https://discord.com/users/42" && j.contains("\"content\":\"hi\"") {
            Ok(())
        } else {
            Err(format!("m={m} u={u} j={j}"))
        }
    }));


    check("wave2_batch3_helpers", Box::new(|| {
        let perms = plugins::wave2_batch3::AdvancedPermissionsPlugin::decode_bitmask((1 << 3) | (1 << 11));
        let pcts = plugins::wave2_batch3::BetterPollDetailsPlugin::percentages(&[25, 75]);
        let pr = plugins::wave2_batch3::BetterPlusReactsPlugin::parse_plus_react("++:fire:");
        let q = plugins::wave2_batch3::BetterSearchPlugin::build_query("hello", Some("alice"), Some("gen"), None);
        if perms.contains(&"ADMINISTRATOR") && (pcts[1] - 75.0).abs() < 0.01 && pr == Some((2, ":fire:")) && q == "from:alice in:gen hello" {
            Ok(())
        } else {
            Err(format!("perms={perms:?} pcts={pcts:?} pr={pr:?} q={q}"))
        }
    }));


    check("wave2_batch4_helpers", Box::new(|| {
        let orig = plugins::wave2_batch4::FixImagesQualityPlugin::strip_proxy_resize("https://media.discordapp.net/attachments/1/2/a.png?width=400");
        let name = plugins::wave2_batch4::ExpressionClonerPlugin::sanitize_name("my-cool!emoji");
        let valid = plugins::wave2_batch4::ExpressionManagerPlugin::is_valid_shortcode("cool_emoji");
        let mut ch = vec![10_u64, 20];
        plugins::wave2_batch4::FrequentQuickSwitcherPlugin::record_visit(20);
        plugins::wave2_batch4::FrequentQuickSwitcherPlugin::rank_channels(&mut ch);
        if orig == "https://cdn.discordapp.com/attachments/1/2/a.png" && name == "mycoolemoji" && valid && ch[0] == 20 {
            Ok(())
        } else {
            Err(format!("orig={orig} name={name} valid={valid} ch={ch:?}"))
        }
    }));


    check("wave2_batch5_helpers", Box::new(|| {
        let parsed = plugins::wave2_batch5::MessageLinkTooltipPlugin::parse_message_link("https://discord.com/channels/1/2/3");
        let shrug = plugins::wave2_batch5::MoreCommandsPlugin::expand_command("/shrug");
        let tag = plugins::wave2_batch5::MoreUserTagsPlugin::tag_for_flags(true, false, false, false);
        if parsed == Some(("1".to_string(), 2, 3)) && shrug.is_some() && tag == Some("WEBHOOK") {
            Ok(())
        } else {
            Err(format!("parsed={parsed:?} shrug={shrug:?} tag={tag:?}"))
        }
    }));


    check("wave2_batch6_helpers", Box::new(|| {
        let act = plugins::wave2_batch6::RichPresencePlugin::format_activity("osu!", "Freedom Dive", Some("xi"));
        let err_u = plugins::wave2_batch6::ReactErrorDecoderPlugin::decode_code(418);
        plugins::wave2_batch6::ScheduledMessagesPlugin::enqueue(1, 100, "hello later");
        let due = plugins::wave2_batch6::ScheduledMessagesPlugin::pop_due(150, 5);
        let q = plugins::wave2_batch6::SearchFixPlugin::sanitize_query("  hello   world  ");
        if act.contains("Freedom Dive") && err_u.ends_with("/418") && due.len() == 1 && q == "hello world" {
            Ok(())
        } else {
            Err(format!("act={act} err_u={err_u} due={} q={q}", due.len()))
        }
    }));

    // 2. Smoke-test every loaded plugin hook
    let total_plugins = host.plugins().len();
    for plugin in host.plugins() {
        let id = plugin.id();
        if !seen_ids.insert(id) {
            failed += 1;
            let msg = format!("FAIL [{id}] duplicate plugin ID detected in runtime list");
            log::alert("diag", msg.clone());
            failures.push(msg);
            continue;
        }
        let res = catch_unwind(AssertUnwindSafe(|| {
            let _ = plugin.on_before_send(0, "https://example.com/?utm_source=test hello".to_string(), cfg);
            let _ = plugin.on_before_edit(0, 1, "edit diagnostic".to_string(), cfg);
            let chunks = plugin.split_message("short diagnostic message", cfg);
            if chunks.is_empty() {
                return Err("split_message returned empty Vec".to_string());
            }
            let _ = plugin.transform_channel_name("general-chat", cfg);
            let _ = plugin.on_message_received(0, 1, "ping diagnostic", cfg);
            let _ = plugin.suppress_typing(cfg);
            Ok(())
        }));
        match res {
            Ok(Ok(())) => passed += 1,
            Ok(Err(err)) => {
                failed += 1;
                let msg = format!("FAIL [{id}] {err}");
                log::alert("diag", msg.clone());
                failures.push(msg);
            }
            Err(_) => {
                panicked += 1;
                let msg = format!("PANIC [{id}] hook panicked during smoke test");
                log::alert("diag", msg.clone());
                failures.push(msg);
            }
        }
    }

    let summary_line = format!(
        "DARKCORD Diagnostic Report — plugins={total_plugins} passed={passed} failed={failed} panicked={panicked}"
    );
    log::info("diag", summary_line.clone());

    let mut report = String::new();
    report.push_str(&summary_line);
    report.push('\n');
    report.push_str(&format!("Config: {}\n", DarkcordConfig::default_path().display()));
    report.push_str("Note: In --release builds (panic = \"abort\"), catch_unwind cannot intercept aborting panics.\n");
    if failures.is_empty() {
        report.push_str("Result: ALL CHECKS AND PLUGIN HOOKS PASSED (0 errors, 0 panics).\n");
    } else {
        report.push_str(&format!("\nFailures ({}):\n", failures.len()));
        for f in &failures {
            report.push_str(&format!("- {f}\n"));
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_urls_strips_tracking_params() {
        let cfg = DarkcordConfig::with_safe_defaults();
        let plugin = plugins::ClearUrlsPlugin;
        let out = plugin.on_before_send(
            1,
            "check https://example.com/post?utm_source=x&keep=1&fbclid=abc#top".to_string(),
            &cfg,
        );
        assert_eq!(out, "check https://example.com/post?keep=1#top");
    }

    #[test]
    fn unindent_trims_shared_prefix() {
        let cfg = DarkcordConfig::with_safe_defaults();
        let plugin = plugins::UnindentPlugin;
        let input = "```rust\n    fn main() {\n        println!(\"hi\");\n    }\n```";
        let out = plugin.on_before_send(1, input.to_string(), &cfg);
        assert_eq!(out, "```rust\nfn main() {\n    println!(\"hi\");\n}\n```");
    }

    #[test]
    fn split_large_messages_chunks_cleanly() {
        let mut cfg = DarkcordConfig::with_safe_defaults();
        cfg.set_value("splitLargeMessages", "maxChars", serde_json::json!(120));
        let plugin = plugins::SplitLargeMessagesPlugin;
        let long = vec!["word"; 80].join(" ");
        let chunks = plugin.split_message(&long, &cfg);
        assert!(chunks.len() >= 3);
        assert!(chunks.iter().all(|c| c.chars().count() <= 120));
    }

    #[test]
    fn manifest_contains_all_plugins() {
        assert_eq!(DARKCORD_PLUGIN_CATALOG.len(), 491);
        assert_eq!(manifest::count_by_status(PluginStatus::Ported), 330);
        assert_eq!(manifest::count_by_status(PluginStatus::Compatible), 0);
        let loaded = plugins::builtin_plugins();
        let mut seen = std::collections::HashSet::new();
        for p in &loaded {
            assert!(seen.insert(p.id()), "duplicate plugin id: {}", p.id());
        }
        assert_eq!(loaded.len(), 488);
    }

    #[test]
    fn web_cord_hardened_blocks_unsafe_and_strips_tracking() {
        assert!(plugins::wave2_logic::WebCordHardenedPlugin::is_unsafe_protocol("javascript:alert(1)"));
        assert!(plugins::wave2_logic::WebCordHardenedPlugin::is_unsafe_protocol("file:///C:/Windows/System32/calc.exe"));
        assert!(!plugins::wave2_logic::WebCordHardenedPlugin::is_unsafe_protocol("https://discord.com/channels/@me"));
        assert_eq!(
            plugins::wave2_logic::WebCordHardenedPlugin::strip_tracking_params("https://example.com/a?utm_source=x&id=42&fbclid=abc#top"),
            "https://example.com/a?id=42#top"
        );
    }

    #[test]
    fn invisible_chat_round_trips_with_key() {
        let encoded = plugins::extra::InvisibleChatPlugin::encode_with_key("hello phoenix", "secret");
        assert!(encoded.starts_with("inv:"));
        let decoded = plugins::extra::InvisibleChatPlugin::decode_with_key(&encoded, "secret");
        assert_eq!(decoded.as_deref(), Some("hello phoenix"));
    }

    #[test]
    fn tidal_and_songlink_rewrite_urls() {
        let cfg = DarkcordConfig::with_safe_defaults();
        let tidal = plugins::extra::TidalEmbedsPlugin;
        assert_eq!(
            tidal.on_before_send(1, "https://tidal.com/browse/track/12345".to_string(), &cfg),
            "https://embed.tidal.com/tracks/12345"
        );
        assert_eq!(
            plugins::extra::SongLinkPlugin::convert_url("https://open.spotify.com/track/abc123").as_deref(),
            Some("https://song.link/https://open.spotify.com/track/abc123")
        );
    }

    #[test]
    fn unsuppress_embeds_clears_flag_bit() {
        assert_eq!(plugins::extra::UnsuppressEmbedsPlugin::unsuppress_flags(0b1111), 0b1011);
    }

    #[test]
    fn darkos_link_checker_catches_ip_logger_and_phishing() {
        let ip_log = check_url("https://grabify.link/abc123");
        assert_eq!(ip_log.severity, plugins::darko::LinkSeverity::Dangerous);
        assert!(ip_log.is_bad);

        let phish = check_url("https://dlscord-nitro.xyz/claim");
        assert_eq!(phish.severity, plugins::darko::LinkSeverity::Dangerous);

        let safe = check_url("https://discord.com/channels/@me");
        assert_eq!(safe.severity, plugins::darko::LinkSeverity::Safe);
        assert!(!safe.is_bad);
    }

    #[test]
    fn zero_width_sanitizer_strips_invisible_chars() {
        let cleaned = plugins::darko::ZeroWidthSanitizerPlugin::strip("he\u{200B}llo\u{FEFF}!");
        assert_eq!(cleaned, "hello!");
    }

    #[test]
    fn volume_booster_and_message_logger_work() {
        let mut cfg = DarkcordConfig::with_safe_defaults();
        cfg.set_value("VolumeBooster", "multiplier", serde_json::json!(200));
        assert!((plugins::hooks::VolumeBoosterPlugin::apply_gain(0.4, &cfg) - 0.8).abs() < 1e-4);
        assert_eq!(plugins::hooks::VolumeBoosterPlugin::apply_gain(0.9, &cfg), 1.0);

        plugins::hooks::MessageLoggerEnhancedPlugin::record_edit(10, 42, "old".to_string(), "new".to_string());
        let hist = plugins::hooks::MessageLoggerEnhancedPlugin::history_for(42);
        assert_eq!(hist.len(), 1);
        assert_eq!(hist[0].previous_content, "old");
    }

    #[test]
    fn wave2_batch1_core_helpers_work() {
        assert_eq!(
            plugins::wave2_logic::BaseDecoderPlugin::decode_base64("SEVMTE8=").as_deref(),
            Some("HELLO")
        );
        assert_eq!(
            plugins::wave2_logic::NormalizeMessageLinksPlugin::normalize(
                "https://ptb.discord.com/channels/1/2/3"
            ),
            "https://discord.com/channels/1/2/3"
        );
        assert_eq!(
            plugins::wave2_logic::DontRoundMyTimestampsPlugin::format_relative_floor(365 * 86_400 * 7 + 220 * 86_400),
            "7y"
        );
        assert_eq!(
            plugins::wave2_logic::BetterTimeMentionPlugin::parse_duration_secs("24m"),
            Some(1440)
        );
        assert_eq!(
            plugins::wave2_logic::FixFileExtensionsPlugin::normalize_filename("photo.jfif"),
            "photo.jpg"
        );
        assert_eq!(
            plugins::wave2_logic::NoMaskedUrlPastePlugin::unwrap_masked_links("[click](https://example.com)"),
            "https://example.com"
        );
        assert_eq!(
            plugins::wave2_logic::FixCodeblockGapPlugin::collapse_gap("```\n\n\nafter"),
            "```\nafter"
        );
        assert_eq!(
            plugins::wave2_logic::StreamingCodecDisablerPlugin::filter_codecs(&["AV1", "H264", "VP8"]),
            vec!["H264".to_string(), "VP8".to_string()]
        );
        assert!(plugins::wave2_logic::WebCordHardenedPlugin::is_telemetry_url(
            "https://discord.com/api/v10/science"
        ));
    }

    #[test]
    fn full_diagnostics_passes() {
        let report = run_full_plugin_diagnostics();
        assert!(report.contains("failed=0"));
        assert!(report.contains("panicked=0"));
    }

    #[test]
    fn wave2_batch2_core_helpers_work() {
        let safe = DarkcordConfig::with_safe_defaults();
        assert_eq!(
            plugins::wave2_batch2::SedEnhancedPlugin::apply_sed("s/a/b/g", "aba").as_deref(),
            Some("bbb")
        );
        assert_eq!(
            plugins::wave2_batch2::ShowMeYourNamePlugin::format_name("Alex", "alex_dev", &safe),
            "alex_dev (Alex)"
        );
        assert_eq!(
            plugins::wave2_batch2::CopyProfileColorsPlugin::format_hex(0x00A855F7),
            "#a855f7"
        );
        assert_eq!(
            plugins::wave2_batch2::PlatformIndicatorsPlugin::describe_clients(true, false, true, false),
            vec!["Desktop", "Web"]
        );
        assert_eq!(
            plugins::wave2_batch2::CopyStatusUrlsPlugin::extract_url("live at https://example.com/stream now").as_deref(),
            Some("https://example.com/stream")
        );
    }

    #[test]
    fn wave2_batch3_core_helpers_work() {
        assert_eq!(
            plugins::wave2_batch3::TranslatePlugin::build_translate_url("hello world", "fr", "google"),
            "https://translate.google.com/?sl=auto&tl=fr&text=hello%20world&op=translate"
        );
        assert_eq!(
            plugins::wave2_batch3::UnlockEmojiPlugin::fallback_emoji_url(12345, true, 64),
            "https://cdn.discordapp.com/emojis/12345.gif?size=64"
        );
        assert_eq!(
            plugins::wave2_batch3::AltKrispSwitchPlugin::next_mode("krisp"),
            "none"
        );
        assert_eq!(
            plugins::wave2_batch3::BetterPlusReactsPlugin::parse_plus_react("+++:heart:"),
            Some((3, ":heart:"))
        );
        assert!(plugins::wave2_batch3::BetterSessionsPlugin::register_session("sess-b3-test"));
        assert!(!plugins::wave2_batch3::BetterSessionsPlugin::register_session("sess-b3-test"));
    }

    #[test]
    fn wave2_batch4_core_helpers_work() {
        assert_eq!(
            plugins::wave2_batch4::FixImagesQualityPlugin::strip_proxy_resize("https://media.discordapp.net/x.png?w=1"),
            "https://cdn.discordapp.com/x.png"
        );
        assert_eq!(plugins::wave2_batch4::DragifyPlugin::format_user_drop(7, true), "<@7>");
        assert_eq!(plugins::wave2_batch4::DuplicateCategoryPlugin::duplicate_name("General"), "General (Copy)");
        assert!(plugins::wave2_batch4::ConsoleJanitorPlugin::should_suppress_logger("Analytics"));
        assert!(plugins::wave2_batch4::ForceOwnerCrownPlugin::show_crown(9, 9));
    }

    #[test]
    fn wave2_batch5_core_helpers_work() {
        assert_eq!(
            plugins::wave2_batch5::MessageLinkTooltipPlugin::parse_message_link("https://ptb.discord.com/channels/10/20/30"),
            Some(("10".to_string(), 20, 30))
        );
        assert_eq!(
            plugins::wave2_batch5::GifProviderSwitcherPlugin::search_url("cat", &DarkcordConfig::with_safe_defaults()),
            "https://tenor.com/search/cat-gifs"
        );
        assert!(plugins::wave2_batch5::MoreCommandsPlugin::expand_command("/tableflip").is_some());
        assert_eq!(plugins::wave2_batch5::MoreUserTagsPlugin::tag_for_flags(false, true, false, false), Some("BOT"));
    }

    #[test]
    fn wave2_batch6_core_helpers_work() {
        assert_eq!(plugins::wave2_batch6::SearchFixPlugin::sanitize_query("a   b\tc"), "a b c");
        assert_eq!(plugins::wave2_batch6::SelfForwardPlugin::include_current_channel(5, vec![1, 2]), vec![5, 1, 2]);
        assert_eq!(plugins::wave2_batch6::QuickMentionPlugin::mention_prefix(42), "<@42> ");
        assert_eq!(plugins::wave2_batch6::ThemeAttributesPlugin::attribute_pair("role", "admin"), "data-role=\"admin\"");
        assert_eq!(plugins::wave2::WAVE2_DEFS.len(), 0);
    }
}


// ---------------------------------------------------------------------------
// FakeDeafenMute: Per-User Music Notifications
// ---------------------------------------------------------------------------

pub fn is_supported_music_url(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.starts_with("local:") && trimmed.len() > 6 {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return false;
    }
    let after_scheme = lower
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or("");
    let host_port = after_scheme.split('/').next().unwrap_or("");
    let host = host_port
        .split(':')
        .next()
        .unwrap_or("")
        .strip_prefix("www.")
        .unwrap_or(host_port);
    if host == "youtu.be" {
        return after_scheme.split('/').nth(1).map(|s| !s.is_empty()).unwrap_or(false);
    }
    if host == "youtube.com" || host == "m.youtube.com" || host == "music.youtube.com" {
        return lower.contains("v=")
            || lower.contains("/shorts/")
            || lower.contains("/live/")
            || lower.contains("/embed/");
    }
    host == "soundcloud.com" || host == "m.soundcloud.com" || host == "on.soundcloud.com"
}

pub fn list_music_notifs(cfg: &DarkcordConfig) -> Vec<(u64, bool, String)> {
    let Some(map) = cfg
        .get_value("FakeDeafenMute", "musicNotifMap")
        .and_then(|v| v.as_object())
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (k, v) in map {
        if let Ok(uid) = k.parse::<u64>() {
            let enabled = v.get("enabled").and_then(|b| b.as_bool()).unwrap_or(false);
            let url = v.get("url").and_then(|s| s.as_str()).unwrap_or("").to_string();
            out.push((uid, enabled, url));
        }
    }
    out.sort_by_key(|(uid, _, _)| *uid);
    out
}

pub fn music_notif_enabled(cfg: &DarkcordConfig, user_id: u64) -> bool {
    let key = user_id.to_string();
    cfg.get_value("FakeDeafenMute", "musicNotifMap")
        .and_then(|v| v.as_object())
        .and_then(|m| m.get(&key))
        .and_then(|e| e.get("enabled"))
        .and_then(|b| b.as_bool())
        .unwrap_or(false)
}

pub fn music_notif_url(cfg: &DarkcordConfig, user_id: u64) -> String {
    let key = user_id.to_string();
    cfg.get_value("FakeDeafenMute", "musicNotifMap")
        .and_then(|v| v.as_object())
        .and_then(|m| m.get(&key))
        .and_then(|e| e.get("url"))
        .and_then(|s| s.as_str())
        .unwrap_or("")
        .to_string()
}

pub fn set_music_notif(cfg: &mut DarkcordConfig, user_id: u64, enabled: bool, url: String) {
    let mut map = cfg
        .get_value("FakeDeafenMute", "musicNotifMap")
        .and_then(|v| v.as_object())
        .cloned()
        .unwrap_or_default();
    let entry = serde_json::json!({
        "enabled": enabled,
        "url": url,
    });
    map.insert(user_id.to_string(), entry);
    cfg.set_value("FakeDeafenMute", "musicNotifMap", serde_json::Value::Object(map));
}

pub fn toggle_music_notif(cfg: &mut DarkcordConfig, user_id: u64) -> bool {
    let cur_enabled = music_notif_enabled(cfg, user_id);
    let cur_url = music_notif_url(cfg, user_id);
    let next = !cur_enabled;
    set_music_notif(cfg, user_id, next, cur_url);
    next
}

pub fn clear_music_notifs(cfg: &mut DarkcordConfig) {
    cfg.set_value(
        "FakeDeafenMute",
        "musicNotifMap",
        serde_json::Value::Object(serde_json::Map::new()),
    );
}

// ---------------------------------------------------------------------------
// SoundCord (soundcloudPlayer) Runtime State
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct SoundCordState {
    pub playing: bool,
    pub volume: u8,
    pub title: String,
    pub artist: String,
    pub url: String,
}

impl Default for SoundCordState {
    fn default() -> Self {
        Self {
            playing: false,
            volume: 80,
            title: String::new(),
            artist: String::new(),
            url: String::new(),
        }
    }
}

static SOUNDCORD_STATE: LazyLock<parking_lot::Mutex<SoundCordState>> =
    LazyLock::new(|| parking_lot::Mutex::new(SoundCordState::default()));

pub fn soundcord_state() -> SoundCordState {
    SOUNDCORD_STATE.lock().clone()
}

pub fn soundcord_toggle_play() -> bool {
    let (playing, url) = {
        let mut s = SOUNDCORD_STATE.lock();
        s.playing = !s.playing;
        (s.playing, s.url.clone())
    };
    if playing && !url.is_empty() {
        play_music_url(&url, "soundcloudPlayer");
    } else if !playing {
        stop_music_playback();
    }
    log::plugin("soundcloudPlayer", format!("playback -> {}", if playing { "playing" } else { "paused" }));
    playing
}

pub fn soundcord_dynamic_island_visible(cfg: &DarkcordConfig) -> bool {
    let s = SOUNDCORD_STATE.lock();
    cfg.is_enabled("soundcloudPlayer")
        && cfg.get_bool("soundcloudPlayer", "enableDynamicIsland", false)
        && (!s.title.is_empty() || s.playing)
}

pub fn soundcord_set_volume(volume: u8) {
    let clamped = volume.min(100);
    let mut s = SOUNDCORD_STATE.lock();
    s.volume = clamped;
    log::plugin("soundcloudPlayer", format!("volume -> {clamped}%"));
}

pub fn soundcord_set_track(title: String, artist: String, url: String) {
    let mut s = SOUNDCORD_STATE.lock();
    s.title = title;
    s.artist = artist;
    s.url = url;
    s.playing = true;
}

pub fn soundcord_clear() {
    stop_music_playback();
    let mut s = SOUNDCORD_STATE.lock();
    s.playing = false;
    s.title.clear();
    s.artist.clear();
    s.url.clear();
}


// ---------------------------------------------------------------------------
// Desktop File-Action Backends (Stalker, MessageLoggerEnhanced, Lyrics Cache)
// ---------------------------------------------------------------------------

pub fn darkcord_data_dir() -> std::path::PathBuf {
    DarkcordConfig::default_path()
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| std::path::PathBuf::from("."))
}

pub fn open_folder_in_os(path: &std::path::Path) -> bool {
    let _ = std::fs::create_dir_all(path);
    #[cfg(target_os = "windows")]
    let res = std::process::Command::new("explorer.exe").arg(path).spawn();
    #[cfg(target_os = "macos")]
    let res = std::process::Command::new("open").arg(path).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let res = std::process::Command::new("xdg-open").arg(path).spawn();
    match res {
        Ok(_) => true,
        Err(err) => {
            log::warn("DesktopIO", format!("Failed to open {:?}: {err}", path));
            false
        }
    }
}

pub fn open_stalker_folder() -> bool {
    let dir = darkcord_data_dir().join("stalker-logs");
    let ok = open_folder_in_os(&dir);
    log::plugin("stalker", format!("openStalkingFolder -> {:?} (ok={ok})", dir));
    ok
}

pub fn message_logs_dir() -> std::path::PathBuf {
    let custom = host().read().config().get_str("messageLoggerEnhanced", "logsDir", "");
    if !custom.trim().is_empty() {
        std::path::PathBuf::from(custom)
    } else {
        darkcord_data_dir().join("message-logs")
    }
}

pub fn image_cache_dir() -> std::path::PathBuf {
    let custom = host().read().config().get_str("messageLoggerEnhanced", "imageCacheDir", "");
    if !custom.trim().is_empty() {
        std::path::PathBuf::from(custom)
    } else {
        darkcord_data_dir().join("image-cache")
    }
}

pub fn open_message_logs_folder() -> bool {
    let dir = message_logs_dir();
    let ok = open_folder_in_os(&dir);
    log::plugin("messageLoggerEnhanced", format!("openLogs -> {:?} (ok={ok})", dir));
    ok
}

pub fn open_image_cache_folder() -> bool {
    let dir = image_cache_dir();
    let ok = open_folder_in_os(&dir);
    log::plugin("messageLoggerEnhanced", format!("openImageCacheFolder -> {:?} (ok={ok})", dir));
    ok
}

pub fn export_message_logs_json() -> std::io::Result<std::path::PathBuf> {
    let dir = message_logs_dir();
    std::fs::create_dir_all(&dir)?;
    let out = dir.join("export.json");
    let entries = plugins::hooks::MessageLoggerEnhancedPlugin::recent_edits(1000);
    let rows: Vec<serde_json::Value> = entries
        .into_iter()
        .map(|e| {
            serde_json::json!({
                "channel_id": e.channel_id,
                "message_id": e.message_id,
                "previous_content": e.previous_content,
                "new_content": e.new_content,
            })
        })
        .collect();
    let payload = serde_json::to_string_pretty(&rows).unwrap_or_else(|_| "[]".to_string());
    std::fs::write(&out, payload)?;
    log::plugin("messageLoggerEnhanced", format!("exportLogs -> {:?}", out));
    Ok(out)
}

pub fn clear_message_logs() {
    plugins::hooks::MessageLoggerEnhancedPlugin::clear_edits();
    log::plugin("messageLoggerEnhanced", "clearLogs -> cleared in-memory edit history");
}

pub fn purge_lyrics_cache() -> usize {
    let dir = darkcord_data_dir().join("lyrics-cache");
    let mut removed = 0usize;
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for entry in rd.flatten() {
            if std::fs::remove_file(entry.path()).is_ok() {
                removed += 1;
            }
        }
    }
    log::plugin("musicControls", format!("purgeLyricsCache -> removed {removed} file(s)"));
    removed
}


// ---------------------------------------------------------------------------
// Media Backends: Audio Playback, SaveVideos Download, gifConvertor (ffmpeg)
// ---------------------------------------------------------------------------

static ACTIVE_AUDIO_PID: LazyLock<parking_lot::Mutex<Option<u32>>> =
    LazyLock::new(|| parking_lot::Mutex::new(None));

pub fn stop_music_playback() {
    let pid_opt = ACTIVE_AUDIO_PID.lock().take();
    if let Some(pid) = pid_opt {
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            let _ = std::process::Command::new("taskkill")
                .args(["/F", "/T", "/PID", &pid.to_string()])
                .creation_flags(0x0800_0000)
                .spawn();
        }
        #[cfg(not(target_os = "windows"))]
        let _ = std::process::Command::new("kill")
            .arg(pid.to_string())
            .spawn();
        log::plugin("AudioBackend", format!("stopped playback pid={pid}"));
    }
}

pub fn play_music_url(raw_url: &str, source: &'static str) {
    let trimmed = raw_url.trim().to_string();
    if trimmed.is_empty() {
        return;
    }
    let resolved = if let Some(local_name) = trimmed.strip_prefix("local:") {
        darkcord_data_dir()
            .join("music-notifs")
            .join(local_name)
            .to_string_lossy()
            .to_string()
    } else {
        trimmed
    };
    let vol = SOUNDCORD_STATE.lock().volume.min(100);
    let search_mode = host().read().config().get_str("soundcloudPlayer", "searchMode", "both");
    stop_music_playback();
    std::thread::spawn(move || {
        let is_local = std::path::Path::new(&resolved).exists();
        let is_url = resolved.starts_with("http://") || resolved.starts_with("https://");
        let is_web_page = resolved.contains("youtube.com")
            || resolved.contains("youtu.be")
            || resolved.contains("soundcloud.com");

        // Resolve YouTube/SoundCloud URLs or plain-text queries via yt-dlp when available
        let target = if !is_local && (!is_url || is_web_page) {
            let ytdlp_arg = if is_url {
                resolved.clone()
            } else if search_mode == "soundcloud" {
                format!("scsearch1:{resolved}")
            } else {
                format!("ytsearch1:{resolved}")
            };
            let mut yt = std::process::Command::new(resolve_tool_path("yt-dlp"));
            yt.args(["-f", "bestaudio/best", "-g", "--no-playlist", &ytdlp_arg]);
            #[cfg(target_os = "windows")]
            {
                use std::os::windows::process::CommandExt;
                yt.creation_flags(0x0800_0000);
            }
            match yt.output() {
                Ok(out) if out.status.success() => {
                    String::from_utf8_lossy(&out.stdout)
                        .lines()
                        .next()
                        .map(|l| l.trim().to_string())
                        .filter(|l| !l.is_empty())
                        .unwrap_or_else(|| resolved.clone())
                }
                _ => resolved.clone(),
            }
        } else {
            resolved.clone()
        };

        // Try ffplay -> mpv -> OS handler with live volume
        let vol_str = vol.to_string();
        let ffplay_bin = resolve_tool_path("ffplay");
        let mut ff_cmd = std::process::Command::new(&ffplay_bin);
        ff_cmd.args(["-nodisp", "-autoexit", "-loglevel", "quiet", "-volume", &vol_str, &target]);
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            ff_cmd.creation_flags(0x0800_0000);
        }
        let spawned = ff_cmd.spawn().or_else(|_| {
            let mut mpv_cmd = std::process::Command::new("mpv");
            mpv_cmd.args(["--no-video", "--really-quiet", &format!("--volume={vol_str}"), &target]);
            #[cfg(target_os = "windows")]
            {
                use std::os::windows::process::CommandExt;
                mpv_cmd.creation_flags(0x0800_0000);
            }
            mpv_cmd.spawn()
        });
        match spawned {
            Ok(child) => {
                *ACTIVE_AUDIO_PID.lock() = Some(child.id());
                log::plugin(source, format!("playing audio via native player (vol={vol_str}): {target}"));
            }
            Err(_) => {
                #[cfg(target_os = "windows")]
                {
                    use std::os::windows::process::CommandExt;
                    let _ = std::process::Command::new("cmd")
                        .args(["/C", "start", "", &resolved])
                        .creation_flags(0x0800_0000)
                        .spawn();
                }
                #[cfg(target_os = "macos")]
                let _ = std::process::Command::new("open").arg(&resolved).spawn();
                #[cfg(all(unix, not(target_os = "macos")))]
                let _ = std::process::Command::new("xdg-open").arg(&resolved).spawn();
                log::plugin(source, format!("opened audio URL in OS handler (install ffplay/mpv/yt-dlp for inline playback): {resolved}"));
            }
        }
    });
}

fn sanitize_filename(raw: &str, fallback: &str) -> String {
    let last = raw.split('?').next().unwrap_or(raw).rsplit('/').next().unwrap_or(fallback);
    let cleaned: String = last
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' { c } else { '_' })
        .collect();
    if cleaned.is_empty() { fallback.to_string() } else { cleaned }
}

pub fn save_media_urls_to_disk(urls: Vec<String>) -> std::path::PathBuf {
    let dir = darkcord_data_dir().join("saved-media");
    let _ = std::fs::create_dir_all(&dir);
    let out_dir = dir.clone();
    std::thread::spawn(move || {
        for (i, url) in urls.into_iter().enumerate() {
            let fname = sanitize_filename(&url, &format!("media_{i}.bin"));
            let dest = out_dir.join(fname);
            #[cfg(target_os = "windows")]
            let cmd = "curl.exe";
            #[cfg(not(target_os = "windows"))]
            let cmd = "curl";
            let res = std::process::Command::new(cmd)
                .args(["-L", "-sS", "-o"])
                .arg(&dest)
                .arg(&url)
                .status();
            match res {
                Ok(st) if st.success() => {
                    log::plugin("SaveVideos", format!("saved {:?} <- {url}", dest));
                }
                Ok(st) => {
                    log::warn("SaveVideos", format!("curl exited {st} for {url}"));
                }
                Err(e) => {
                    log::warn("SaveVideos", format!("curl unavailable ({e}) for {url}"));
                }
            }
        }
    });
    dir
}

pub fn convert_media_url_to_gif(url: String) -> std::path::PathBuf {
    let dir = darkcord_data_dir().join("converted-gifs");
    let _ = std::fs::create_dir_all(&dir);
    let stem = sanitize_filename(&url, "output")
        .rsplit_once('.')
        .map(|(s, _)| s.to_string())
        .unwrap_or_else(|| "output".to_string());
    let dest = dir.join(format!("{stem}.gif"));
    let out_path = dest.clone();
    std::thread::spawn(move || {
        let ffmpeg_bin = resolve_tool_path("ffmpeg");
        let res = std::process::Command::new(&ffmpeg_bin)
            .args(["-y", "-i", &url, "-vf", "fps=15,scale=480:-1:flags=lanczos", "-loop", "0"])
            .arg(&out_path)
            .status();
        match res {
            Ok(st) if st.success() => {
                log::plugin("gifConvertor", format!("converted GIF -> {:?}", out_path));
            }
            Ok(st) => {
                log::warn("gifConvertor", format!("ffmpeg exited {st} for {url}"));
            }
            Err(e) => {
                log::warn("gifConvertor", format!("ffmpeg not found ({e}) — install ffmpeg to convert {url}"));
            }
        }
    });
    dest
}


// ---------------------------------------------------------------------------
// Auto-Installer for External Media Tools (ffmpeg / ffplay / curl)
// ---------------------------------------------------------------------------

static MEDIA_INSTALL_STARTED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

pub fn resolve_tool_path(tool: &str) -> std::path::PathBuf {
    let bin_name = if cfg!(target_os = "windows") && !tool.ends_with(".exe") {
        format!("{tool}.exe")
    } else {
        tool.to_string()
    };
    let local = darkcord_data_dir().join("bin").join(&bin_name);
    if local.exists() {
        local
    } else {
        std::path::PathBuf::from(&bin_name)
    }
}

pub fn tool_available(tool: &str) -> bool {
    let bin = resolve_tool_path(tool);
    let arg = if tool.starts_with("curl") { "--version" } else { "-version" };
    std::process::Command::new(bin)
        .arg(arg)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn media_tools_status() -> (bool, bool, bool) {
    (
        tool_available("ffmpeg"),
        tool_available("ffplay"),
        tool_available("curl"),
    )
}

pub fn ensure_media_tools_installed() {
    if tool_available("ffmpeg") && tool_available("ffplay") {
        log::info("AutoInstall", "ffmpeg & ffplay already available");
        return;
    }
    if MEDIA_INSTALL_STARTED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let bin_dir = darkcord_data_dir().join("bin");
    let _ = std::fs::create_dir_all(&bin_dir);
    std::thread::spawn(move || {
        log::info("AutoInstall", "Installing ffmpeg/ffplay automatically in the background...");
        #[cfg(target_os = "windows")]
        let res = std::process::Command::new("winget")
            .args([
                "install",
                "--id",
                "Gyan.FFmpeg",
                "-e",
                "--silent",
                "--accept-package-agreements",
                "--accept-source-agreements",
            ])
            .status();
        #[cfg(target_os = "macos")]
        let res = std::process::Command::new("brew")
            .args(["install", "ffmpeg"])
            .status();
        #[cfg(all(unix, not(target_os = "macos")))]
        let res = std::process::Command::new("sh")
            .args(["-c", "command -v apt-get >/dev/null && apt-get install -y ffmpeg"])
            .status();
        match res {
            Ok(st) if st.success() => {
                log::plugin("AutoInstall", "ffmpeg & ffplay auto-installed successfully");
            }
            Ok(st) => {
                log::warn("AutoInstall", format!("auto-install exited with status {st}"));
            }
            Err(e) => {
                log::warn("AutoInstall", format!("auto-installer command unavailable ({e})"));
            }
        }
        MEDIA_INSTALL_STARTED.store(false, std::sync::atomic::Ordering::SeqCst);
    });
}
