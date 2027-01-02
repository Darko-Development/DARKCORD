//! DARKCORD Plugins & Diagnostics UI for `phoenix-settings-ui`.
//!
//! Styled closely after DARKCORD's Equicord/Vencord Plugins tab:
//! - Dark-purple hero banner with badge pill & quick action buttons
//! - Four accent-lined stat cards (Enabled, Total Loaded, Cataloged, DOM/CSS Only)
//! - Category filter pill bar (All, Enabled, Security & Utility, Messages & Chat,
//!   Voice & Audio, Privacy & Status, Media & Embeds, Moderation & Tools, Utilities)
//! - Two-column dark plugin cards with purple active border, category badge,
//!   ON/OFF toggle button, description, and live runtime status footer.

use std::sync::LazyLock;

use gpui::{AnyElement, Context, IntoElement, ParentElement, SharedString, Styled, div, prelude::*, rgb};
use parking_lot::Mutex;
use phoenix_darkcord::{DarkcordConfig, settings_view};
use phoenix_theme::{c, generated::idx, tok};
use phoenix_ui_kit::controls::{self, BtnKind};

use crate::view::SettingsViewHost;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CategoryFilter {
    All,
    Enabled,
    Starred,
    Security,
    Chat,
    Voice,
    Privacy,
    Media,
    Moderation,
    Utilities,
}

impl CategoryFilter {
    const ALL: &[CategoryFilter] = &[
        Self::All,
        Self::Enabled,
        Self::Starred,
        Self::Security,
        Self::Chat,
        Self::Voice,
        Self::Privacy,
        Self::Media,
        Self::Moderation,
        Self::Utilities,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Enabled => "Enabled",
            Self::Starred => "Starred",
            Self::Security => "Security",
            Self::Chat => "Chat & Messages",
            Self::Voice => "Voice & Audio",
            Self::Privacy => "Privacy",
            Self::Media => "Media",
            Self::Moderation => "Moderation",
            Self::Utilities => "Utilities",
        }
    }
}

static SELECTED_SETTINGS_PLUGIN: LazyLock<Mutex<Option<&'static str>>> = LazyLock::new(|| Mutex::new(None));
static ACTIVE_FILTER: LazyLock<Mutex<CategoryFilter>> =
    LazyLock::new(|| Mutex::new(CategoryFilter::All));

static LAST_LOGS_STATUS: LazyLock<Mutex<Option<String>>> = LazyLock::new(|| Mutex::new(None));

fn classify(id: &str) -> CategoryFilter {
    match id {
        "darkosLinkChecker" | "zeroWidthSanitizer" | "clearURLs" | "mullvadDNS"
        | "antiDeleteMessage" | "relationshipNotifier" | "crashHandler" | "equicordHelper"
        | "keepCurrentChannel" | "showID" | "validUser" | "validReply" | "ClientDiagnostics"
        | "noNitroUpsell" | "autoCorrect" | "fastPFP" | "SaveProfile" | "autoStealAvatar"
        | "webCordHardened" | "alwaysTrust" | "privateSearchEngine.desktop" => CategoryFilter::Security,

        "unindent" | "splitLargeMessages" | "signature" | "talkInReverse" | "writeUpperCase"
        | "polishWording" | "googleThat" | "atSomeone" | "silentMessageToggle" | "fastPing"
        | "abreviation" | "messageLoggerEnhanced" | "autoModBypass" | "autoReply"
        | "autoResponder" | "betterCommands" | "cleanChannelName" | "hopOn" | "husk"
        | "ingtoninator" | "invisibleChat.desktop" | "jumpTo" | "lastActive" | "messageNotifier"
        | "pingNotifications" | "selfDestruct" | "smartPingFilters" | "autoTranslateDarkcord"
        | "silentDelete" | "silentEdit" | "massMention" | "animalese" | "baseDecoder"
        | "normalizeMessageLinks" | "sendTimestamps" | "betterTimeMention" | "textReplace"
        | "noMaskedUrlPaste" | "fixCodeblockGap" | "sedEnhanced" | "moreCommands"
        | "scheduledMessages" | "messageLatency" | "messageBurst" => CategoryFilter::Chat,

        "VolumeBooster" | "audioLimiter" | "voiceJoinMessages" | "vcNarrator" | "voiceChatUtils"
        | "voiceRejoin" | "waitForSlot" | "callTimer" | "disableCallIdle" | "ignoreCalls"
        | "antiMoveDeco" | "autoUnmute" | "autoMute" | "autoDeco" | "FakeDeafenMute"
        | "voiceChannelSearch" | "instantScreenshare" | "fixScreenshare" | "screenShareAlert"
        | "voiceHighQuality" | "voiceStats" | "voiceChannelLog" | "silentCall" | "voiceDictation"
        | "voiceMessages" | "altKrispSwitch" | "blockKrisp" | "micLoopbackTester"
        | "noPushToTalk" | "vcDoubleClick" | "vcNarratorCustom" | "voiceMessagesInBackground" => CategoryFilter::Voice,

        "silentTyping" | "streamerModeOnStream" | "statusWhileActive.desktop" | "autoAFK"
        | "autoDndWhilePlaying.discordDesktop" | "bypassStatus" | "noDMWhileStreaming"
        | "statusCycler" | "steamStatusSync" | "detectBlock" | "lastSeen" | "typingFriends"
        | "stalker" | "fakeFriends" | "fakeAccount" | "spotifyActivityToggle"
        | "spotifyShareCommands" | "silenceUsers" | "noReplyMention" | "noBlockedMessages"
        | "customIdle" | "streamProof" | "noRPC.discordDesktop" | "noDeepLinks.web" => CategoryFilter::Privacy,

        "tidalEmbeds" | "songLink.desktop" | "unsuppressEmbeds" | "showMessageEmbeds"
        | "messageLinkEmbeds" | "saveFavoriteGIFs" | "SaveVideos" | "imageLink"
        | "hideAttachments" | "clipUpload.desktop" | "bigFileUpload" | "fixFileExtensions"
        | "imageFilename" | "reverseImageSearch" | "openInMpv" | "viewIcons"
        | "gifConvertor" | "fixImagesQuality" | "gifCollections" | "gifPaste"
        | "gifProviderSwitcher" | "streamingCodecDisabler" | "blurNsfw" => CategoryFilter::Media,

        "fastDeleteChannels" | "pauseInvitesForever" | "muteAllServers" | "newGuildSettings"
        | "inRole" | "lockGroup" | "staffDetector" | "ClearDMs" | "ClearGroups"
        | "mutualScanner" | "Surveillance" | "sharePerms" | "antiNickname" | "autoClaim"
        | "friendInvites" | "cancelFriendRequest" | "messageCleaner" | "advancedPermissions"
        | "clickableRoles" | "clientSideBlock" | "permissionFreeWill" => CategoryFilter::Moderation,

        _ => CategoryFilter::Utilities,
    }
}

fn is_live_runtime_hook(id: &str) -> bool {
    matches!(
        id,
        "clearURLs"
            | "darkosLinkChecker"
            | "zeroWidthSanitizer"
            | "unindent"
            | "splitLargeMessages"
            | "silentTyping"
            | "silentMessageToggle"
            | "talkInReverse"
            | "writeUpperCase"
            | "signature"
            | "googleThat"
            | "atSomeone"
            | "polishWording"
            | "cleanChannelName"
            | "messageLoggerEnhanced"
            | "antiDeleteMessage"
            | "normalizeMessageLinks"
            | "sendTimestamps"
            | "betterTimeMention"
            | "textReplace"
            | "noMaskedUrlPaste"
            | "fixCodeblockGap"
            | "baseDecoder"
            | "moreCommands"
            | "moyai"
            | "tidalEmbeds"
            | "VolumeBooster"
            | "sendTrail"
            | "streaks"
            | "frequentQuickSwitcher"
            | "voiceChannelLog"
            | "voiceJoinMessages"
            | "vcNarrator"
            | "statusWhileActive.desktop"
            | "voiceStats"
            | "typingFriends"
            | "homeTyping"
            | "iRememberYou"
            | "lastSeen"
            | "stalker"
            | "openInApp"
            | "webCordHardened"
            | "alwaysTrust"
            | "noBlockedMessages"
            | "silenceUsers"
            | "userMessagesPronouns"
            | "notificationVolume"
            | "silentCall"
            | "title"
            | "pluginStars"
            | "silentEdit"
            | "silentDelete"
            | "callTimer"
            | "disableCallIdle"
            | "autoMute"
            | "autoUnmute"
            | "antiMoveDeco"
            | "autoDeco"
            | "Surveillance"
            | "detectBlock"
            | "showID"
            | "songLink.desktop"
            | "FakeDeafenMute"
            | "fakeFriends"
            | "bigFileUpload"
            | "voiceChannelSearch"
            | "voiceDictation"
            | "voiceMessages"
            | "previewMessage"
            | "selfDestruct"
            | "messageCleaner"
            | "soundcloudPlayer"
            | "musicControls"
            | "pinDms"
            | "autoReply"
            | "autoResponder"
            | "autoCorrect"
            | "abreviation"
            | "SaveVideos"
            | "gifConvertor"
            | "hideAttachments"
            | "reverseImageSearch"
            | "viewIcons"
            | "fastPFP"
            | "autoStealAvatar"
            | "noUnblockToJump"
            | "realtimeTimestamps"
            | "showHiddenThings"
            | "fakeAccount"
            | "unlimitedAccounts"
            | "cancelFriendRequest"
            | "mutualScanner"
            | "inRole"
            | "lockGroup"
            | "muteAllServers"
            | "streamProof"
            | "crashHandler"
            | "ClientDiagnostics"
            | "validUser"
            | "noNitroUpsell"
            | "translate"
            | "autoTranslateDarkcord"
            | "spotifyCrack"
            | "channelWallpaper"
            | "DynamicIslande"
            | "SaveProfile"
            | "SaveThem"
            | "SecureBookmarks"
            | "SmoothType"
            | "antiNickname"
            | "audioLimiter"
            | "autoAFK"
            | "autoClaim"
            | "autoModBypass"
            | "customStream"
            | "darkcordAI"
            | "equicordHelper"
            | "equicordToolbox"
            | "fastDiscord"
            | "fastPing"
            | "autoDM"
            | "friendDM"
            | "ignoreCalls"
            | "imageZoom"
            | "liveWallpaper"
            | "massMention"
            | "memberCount"
            | "messageLogger"
            | "mullvadDNS"
            | "noDMWhileStreaming"
            | "privateSearchEngine.desktop"
            | "screenShareAlert"
            | "sharePerms"
            | "smartPingFilters"
            | "staffDetector"
            | "statusCycler"
            | "voiceHighQuality"
            | "passcodeLock"
            | "platformSpoofer"
            | "cursorMacOS"
            | "darkosQualityOfLife"
            | "platformIndicators"
            | "privateBrowser"
            | "serverBadges"
            | "eventLogs"
            | "leaveAllServers"
            | "optimisations"
            | "serverCloner"
            | "showHiddenChannels"
            | "soundPad"
            | "stereoInstaller.desktop"
            | "tokenImporter"
            | "unlockEmoji"
            | "whosWatching"
            | "accountPanelServerProfile"
            | "advancedPermissions"
            | "alwaysAnimate"
            | "alwaysExpandRoles"
            | "animalese"
            | "autoDndWhilePlaying.discordDesktop"
            | "autoJumpToMessage"
            | "autoZipper"
            | "bannersEverywhere"
            | "betterActivities"
            | "betterAudioPlayer.desktop"
            | "betterBackreading"
            | "betterBanReasons"
            | "betterCommands"
            | "betterFolders"
            | "betterForwards"
            | "betterGifPicker"
            | "betterImageEditor"
            | "betterRoleContext"
            | "betterRoleDot"
            | "betterSessions"
            | "betterSettings"
            | "betterYoutubeEmbeds.desktop"
            | "blockKeywords"
            | "blurNsfw"
            | "bypassStatus"
            | "channelBadges"
            | "characterCounter"
            | "clientSideBlock"
            | "clientTheme"
            | "clipsEnhancements.discordDesktop"
            | "commandPalette"
            | "consoleJanitor"
            | "contentWarning"
            | "copyEmojiMarkdown"
            | "cursorBuddy"
            | "customCommands"
            | "customFolderIcons"
            | "customIdle"
            | "customRPC"
            | "customSounds"
            | "customStatusTimeouts"
            | "customTimestamps"
            | "customUserColors"
            | "dearrow"
            | "declutter"
            | "decor"
            | "dragify"
            | "editUsers"
            | "equiTweaks"
            | "equissant"
            | "exitSounds"
            | "experiments"
            | "exportMessages"
            | "expressionManager"
            | "fakeProfileThemes"
            | "fastDeleteChannels"
            | "favEmojiFirst"
            | "favGifSearch"
            | "fileUpload"
            | "findReply"
            | "fixImagesQuality"
            | "fixSpotifyEmbeds.desktop"
            | "fontLoader"
            | "forwardAnywhere"
            | "friendTags"
            | "gameActivityToggle"
            | "ghosted"
            | "channelTabs"
            | "discordDevBanner"
            | "gifCollections"
            | "gifMaker"
            | "gifProviderSwitcher"
            | "githubRepos"
            | "globalBadges"
            | "greetStickerPicker"
            | "hideChatButtons"
            | "hideMessages"
            | "hideServers"
            | "hopOn"
            | "husk"
            | "idleAutoRestart"
            | "ignoreActivities"
            | "imageFilename"
            | "implicitRelationships"
            | "ingtoninator"
            | "instantScreenshare"
            | "invisibleChat.desktop"
            | "inviteDefaults"
            | "ircColors"
            | "jumpscare"
            | "keyboardNavigation"
            | "keyboardSounds"
            | "keywordNotify"
            | "lastfmRichPresence"
            | "limitlessScreenshare"
            | "loadingQuotes"
            | "loginWithQR"
            | "mediaPlaybackSpeed"
            | "mentionAvatars"
            | "messageBurst"
            | "messageClickActions"
            | "messageColors"
            | "messageFetchTimer"
            | "messageLatency"
            | "messageLinkEmbeds"
            | "messageLinkTooltip"
            | "messageNotifier"
            | "messagePeek"
            | "messageTranslate"
            | "middleClickTweaks"
            | "moreQuickReactions"
            | "moreStickers"
            | "moreUserTags"
            | "newGuildSettings"
            | "noMosaic"
            | "noPendingCount"
            | "noReplyMention"
            | "noServerEmojis"
            | "onePingPerDM"
            | "openInMpv"
            | "orbolayBridge"
            | "overrideForumDefaults"
            | "partyMode"
            | "permissionFreeWill"
            | "permissionsViewer"
            | "pictureInPicture"
            | "pingNotifications"
            | "profileSets"
            | "questify"
            | "quickReply"
            | "quickThemeSwitcher.discordDesktop"
            | "quoter"
            | "randomVoice"
            | "readAllNotificationsButton"
            | "recentDMSwitcher"
            | "relationshipNotifier"
            | "replaceGoogleSearch"
            | "replyPingControl"
            | "reviewDB"
            | "richPresence"
            | "roleColorEverywhere"
            | "rpcEditor"
            | "rpcStats"
            | "saveFavoriteGIFs"
            | "scheduledMessages"
            | "secretRingTone"
            | "sedEnhanced"
            | "seeSummaries"
            | "sekaiStickers"
            | "serverInfo"
            | "serverListIndicators"
            | "shikiCodeblocks.desktop"
            | "showAllMessageButtons"
            | "showBadgesInChat"
            | "showConnections"
            | "showMeYourName"
            | "showRolesInChat"
            | "showTimeoutDuration"
            | "sidebarChat"
            | "snowfall"
            | "songSpotlight.desktop"
            | "sortFriendRequests"
            | "spotifyActivityToggle"
            | "statusPresets"
            | "steamStatusSync"
            | "stickerBlocker"
            | "streamingCodecDisabler"
            | "superReactionTweaks"
            | "tiktokTTS"
            | "timezones"
            | "toastNotifications"
            | "toggleVideoBind"
            | "toneIndicators"
            | "translatePlus"
            | "typingIndicator"
            | "typingTweaks"
            | "unitConverter"
            | "universalMention"
            | "unlockedAvatarZoom"
            | "unreadBadgeCount"
            | "urlHighlighter"
            | "userpfp"
            | "usrbg"
            | "vcNarratorCustom"
            | "vcPanelSettings"
            | "viewRaw"
            | "voiceButtons"
            | "voiceChatUtils"
            | "voiceMessageTranscriber.desktop"
            | "voiceRejoin"
            | "waitForSlot"
            | "webContextMenus.web"
            | "webpackTarball"
            | "whitelistedEmojis"
            | "whoReacted"
            | "wigglyText"
            | "xsOverlay"
    )
}

fn humanize_setting_key(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 6);
    for (i, ch) in raw.chars().enumerate() {
        if i == 0 {
            out.extend(ch.to_uppercase());
        } else if ch == '_' || ch == '-' {
            out.push(' ');
        } else if ch.is_uppercase() {
            let prev = raw.chars().nth(i.saturating_sub(1));
            if prev.is_some_and(|p| p.is_lowercase() || p.is_ascii_digit()) {
                out.push(' ');
            }
            out.push(ch);
        } else {
            out.push(ch);
        }
    }
    out
}

fn dc_pill_switch(on: bool) -> gpui::Div {
    let track_bg = if on { rgb(0x7c3aed) } else { rgb(0x3b354d) };
    let track_border = if on { rgb(0x9b6bfa) } else { rgb(0x4f4766) };
    div()
        .w(gpui::px(38.))
        .h(gpui::px(20.))
        .px(gpui::px(2.))
        .rounded_full()
        .flex_none()
        .flex()
        .items_center()
        .when(on, |d| d.justify_end())
        .when(!on, |d| d.justify_start())
        .bg(track_bg)
        .border_1()
        .border_color(track_border)
        .child(
            div()
                .w(gpui::px(14.))
                .h(gpui::px(14.))
                .rounded_full()
                .bg(rgb(0xffffff)),
        )
}

fn compact_btn(id: impl Into<gpui::ElementId>, label: impl Into<SharedString>, kind: BtnKind) -> gpui::Stateful<gpui::Div> {
    let label_ss: SharedString = label.into();
    let label_str = label_ss.as_ref();
    if let Some((key, is_on)) = label_str
        .strip_suffix(": ON")
        .map(|k| (k, true))
        .or_else(|| label_str.strip_suffix(": OFF").map(|k| (k, false)))
    {
        let pretty = humanize_setting_key(key.trim());
        let border = if is_on { rgb(0x5b3fa6) } else { rgb(0x2f2940) };
        let bg = if is_on { rgb(0x1f1930) } else { rgb(0x171421) };
        let hbg = if is_on { rgb(0x271f3b) } else { rgb(0x201c2d) };
        let fg = if is_on { rgb(0xf5f2ff) } else { rgb(0xc4bdd6) };
        return div()
            .id(id)
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .px_3()
            .py(gpui::px(7.))
            .rounded_lg()
            .text_xs()
            .font_weight(gpui::FontWeight::MEDIUM)
            .cursor_pointer()
            .bg(bg)
            .border_1()
            .border_color(border)
            .text_color(fg)
            .hover(move |s| s.bg(hbg).border_color(rgb(0x7c3aed)))
            .child(div().text_ellipsis().child(pretty))
            .child(dc_pill_switch(is_on));
    }

    let (bg, fg, border, hbg) = match kind {
        BtnKind::Primary => (rgb(0x7c3aed), rgb(0xffffff), rgb(0x9b6bfa), rgb(0x6d28d9)),
        BtnKind::Active => (rgb(0x16a34a), rgb(0xffffff), rgb(0x22c55e), rgb(0x15803d)),
        BtnKind::Secondary => (rgb(0x221d30), rgb(0xe4dff2), rgb(0x3a324d), rgb(0x2e2740)),
        _ => (rgb(0x221d30), rgb(0xe4dff2), rgb(0x3a324d), rgb(0x2e2740)),
    };
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .px_3()
        .py(gpui::px(5.))
        .rounded_lg()
        .text_xs()
        .font_weight(gpui::FontWeight::MEDIUM)
        .cursor_pointer()
        .bg(bg)
        .border_1()
        .border_color(border)
        .text_color(fg)
        .hover(move |s| s.bg(hbg))
        .child(label_ss)
}

fn stat_card(title: &'static str, value: String, accent_hex: u32, highlighted: bool) -> gpui::Div {
    let accent_color = rgb(accent_hex);
    let card_bg = rgb(0x181520);
    let border_col = if highlighted { accent_color } else { rgb(0x2d2838) };
    let val_col = if highlighted { accent_color } else { rgb(0xf4f0ff) };

    div()
        .flex()
        .flex_col()
        .gap_1()
        .p_3()
        .flex_1()
        .min_w_0()
        .rounded_md()
        .bg(card_bg)
        .border_1()
        .border_color(border_col)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(0xa39bb5))
                        .child(title),
                )
                .child(
                    div()
                        .p_1()
                        .rounded_full()
                        .bg(accent_color),
                ),
        )
        .child(
            div()
                .text_base()
                .text_color(val_col)
                .child(value),
        )
}

pub fn page<H: SettingsViewHost>(_app: &H, cx: &mut Context<H>) -> AnyElement {
    let accent_purple = rgb(0xa855f7);
    let hero_bg = rgb(0x191026);
    let card_bg = rgb(0x15131c);
    let card_enabled_bg = rgb(0x1d142b);
    let card_border = rgb(0x2a2636);
    let text_primary = rgb(0xf5f2ff);
    let text_muted = rgb(0x9e97b0);
    let live_green = rgb(0x34d399);
    let badge_bg = rgb(0x2a1c3f);

    let summary = settings_view::summary();
    let filter = *ACTIVE_FILTER.lock();

    let all_rows = {
        let host = phoenix_darkcord::host().read();
        settings_view::rows(&host, "")
    };
    let enabled_count = all_rows.iter().filter(|r| r.enabled).count();

    let mut filtered: Vec<_> = all_rows
        .iter()
        .filter(|r| match filter {
            CategoryFilter::All => true,
            CategoryFilter::Enabled => r.enabled,
            CategoryFilter::Starred => phoenix_darkcord::is_starred(r.id),
            other => classify(r.id) == other,
        })
        .collect();
    filtered.sort_by_key(|r| !phoenix_darkcord::is_starred(r.id));

    let mut root = div().flex().flex_col().gap_3().w_full();

    // DARKCORD Hero Banner
    root = root.child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_3()
            .p_3()
            .rounded_md()
            .bg(hero_bg)
            .border_1()
            .border_color(accent_purple)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_base()
                                    .text_color(text_primary)
                                    .child("DARKCORD Plugins"),
                            )
                            .child(
                                div()
                                    .p_1()
                                    
                                    .rounded_full()
                                    .bg(badge_bg)
                                    .text_xs()
                                    .text_color(accent_purple)
                                    .child(format!("{} NATIVE RUST", all_rows.len())),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(text_muted)
                            .child("Toggle plugins on/off below — changes save instantly to darkcord-plugins.json"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap_1()
                    .child(
                        controls::button("darkcord-safe-defaults", "Safe Defaults", BtnKind::Primary)
                            .on_click(cx.listener(|_this, _ev, _w, cx| {
                                let mut host = phoenix_darkcord::host().write();
                                *host.config_mut() = DarkcordConfig::with_safe_defaults();
                                let _ = host.save_config();
                                cx.notify();
                            })),
                    )
                    .child(
                        controls::button("darkcord-security-pack", "Security Pack", BtnKind::Secondary)
                            .on_click(cx.listener(|_this, _ev, _w, cx| {
                                let mut host = phoenix_darkcord::host().write();
                                for id in [
                                    "darkosLinkChecker", "clearURLs", "zeroWidthSanitizer",
                                    "webCordHardened", "normalizeMessageLinks", "antiDeleteMessage",
                                    "messageLoggerEnhanced", "noBlockedMessages", "silenceUsers",
                                ] {
                                    host.set_enabled(id, true);
                                }
                                let _ = host.save_config();
                                cx.notify();
                            })),
                    )
                    .child(
                        controls::button("darkcord-privacy-pack", "Privacy Pack", BtnKind::Secondary)
                            .on_click(cx.listener(|_this, _ev, _w, cx| {
                                let mut host = phoenix_darkcord::host().write();
                                for id in [
                                    "silentTyping", "silentMessageToggle", "noRPC.discordDesktop",
                                    "noDeepLinks.web", "noProfileThemes", "noTypingAnimation",
                                    "noPendingCount", "streamerModeOnStream", "statusWhileActive.desktop",
                                    "lastSeen",
                                ] {
                                    host.set_enabled(id, true);
                                }
                                let _ = host.save_config();
                                cx.notify();
                            })),
                    )
                    .child(
                        controls::button("darkcord-disable-all", "Disable All", BtnKind::Secondary)
                            .on_click(cx.listener(|_this, _ev, _w, cx| {
                                let mut host = phoenix_darkcord::host().write();
                                let ids: Vec<&'static str> = host.plugins().iter().map(|p| p.id()).collect();
                                for id in ids {
                                    host.set_enabled(id, false);
                                }
                                let _ = host.save_config();
                                cx.notify();
                            })),
                    ),
            ),
    );

    // Stat cards row
    root = root.child(
        div()
            .flex()
            .flex_row()
            .gap_2()
            .w_full()
            .child(stat_card("Enabled", enabled_count.to_string(), 0xa855f7, true))
            .child(stat_card("Loaded", all_rows.len().to_string(), 0x34d399, false))
            .child(stat_card("Cataloged", summary.total.to_string(), 0x60a5fa, false))
            .child(stat_card("DOM/CSS Only", summary.incompatible.to_string(), 0x71717a, false)),
    );

    // Category filter pill bar
    let mut pills = div().flex().flex_row().flex_wrap().gap_1().w_full();
    for &cat in CategoryFilter::ALL {
        let selected = cat == filter;
        let label: SharedString = cat.label().into();
        let kind = if selected { BtnKind::Primary } else { BtnKind::Secondary };
        pills = pills.child(
            controls::button(SharedString::from(format!("dc-cat-{:?}", cat)), label, kind)
                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                    *ACTIVE_FILTER.lock() = cat;
                    cx.notify();
                })),
        );
    }
    root = root.child(pills);

    // Active section count
    root = root.child(
        div()
            .text_xs()
            .text_color(text_muted)
            .child(format!("Showing {} of {} plugins • {}", filtered.len(), all_rows.len(), filter.label())),
    );

    // Per-plugin dynamic settings page (opened by each card's ⚙ button)
    let mut settings_modal: Option<AnyElement> = None;
    if let Some(sel_id) = *SELECTED_SETTINGS_PLUGIN.lock() {
        if let Some(sel_row) = all_rows.iter().find(|r| r.id == sel_id) {
            let sel_enabled = sel_row.enabled;
            let sel_cat = classify(sel_id).label();
            let sel_name = sel_row.name;
            let sel_desc: SharedString = if sel_row.description.is_empty() {
                "DARKCORD native Rust plugin".to_string()
            } else {
                sel_row.description.to_string()
            }
            .into();

            let stored_entries: Vec<(String, serde_json::Value)> = {
                let h = phoenix_darkcord::host().read();
                h.config()
                    .settings
                    .get(sel_id)
                    .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                    .unwrap_or_default()
            };

            let mut panel = div()
                .flex()
                .flex_col()
                .gap_2()
                .p_3()
                .w_full()
                .rounded_md()
                .bg(card_enabled_bg)
                .border_1()
                .border_color(accent_purple)
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(text_primary)
                                        .child(format!("⚙ {sel_name} ({sel_id})")),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(text_muted)
                                        .child(format!("{sel_cat} • by Darko (1562110903434879088)")),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .child(
                                    compact_btn(
                                        SharedString::from(format!("dc-cfg-enable-{sel_id}")),
                                        if sel_enabled { "Enabled" } else { "Disabled" },
                                        if sel_enabled { BtnKind::Primary } else { BtnKind::Secondary },
                                    )
                                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                        let mut h = phoenix_darkcord::host().write();
                                        let next = !h.config().is_enabled(sel_id);
                                        h.set_enabled(sel_id, next);
                                        let _ = h.save_config();
                                        cx.notify();
                                    })),
                                )
                                .child(
                                    compact_btn(
                                        SharedString::from(format!("dc-cfg-reset-{sel_id}")),
                                        "Reset",
                                        BtnKind::Secondary,
                                    )
                                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                        let mut h = phoenix_darkcord::host().write();
                                        h.config_mut().settings.remove(sel_id);
                                        let _ = h.save_config();
                                        phoenix_darkcord::log::plugin(sel_id, "Plugin settings reset to defaults");
                                        cx.notify();
                                    })),
                                )
                                .child(
                                    compact_btn("dc-cfg-close", "← Back to Plugins", BtnKind::Secondary)
                                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                            *SELECTED_SETTINGS_PLUGIN.lock() = None;
                                            cx.notify();
                                        })),
                                ),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(text_muted)
                        .child(sel_desc),
                );

            if sel_id == "FakeDeafenMute" {
                let (fm, fd, ctx_ext, badges, music, fm_col, fd_col, badge_emoji) = {
                    let h = phoenix_darkcord::host().read();
                    let c = h.config();
                    (
                        c.get_bool("FakeDeafenMute", "fakeMute", false),
                        c.get_bool("FakeDeafenMute", "fakeDeafen", false),
                        c.get_bool("FakeDeafenMute", "enableContextMenuExtras", true),
                        c.get_bool("FakeDeafenMute", "enableVoiceBadges", true),
                        c.get_bool("FakeDeafenMute", "enableMusicNotifications", false),
                        c.get_str("FakeDeafenMute", "fakeMuteColor", "#f04747"),
                        c.get_str("FakeDeafenMute", "fakeDeafenColor", "#faa61a"),
                        c.get_str("FakeDeafenMute", "voiceBadgeEmoji", "🔊"),
                    )
                };
                panel = panel.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .gap_1()
                                .child(
                                    compact_btn("dc-cfg-fm", format!("fakeMute: {}", if fm { "ON" } else { "OFF" }), if fm { BtnKind::Primary } else { BtnKind::Secondary })
                                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                            let mut h = phoenix_darkcord::host().write();
                                            let next = !h.config().get_bool("FakeDeafenMute", "fakeMute", false);
                                            h.config_mut().set_value("FakeDeafenMute", "fakeMute", serde_json::json!(next));
                                            let _ = h.save_config();
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    compact_btn("dc-cfg-fd", format!("fakeDeafen: {}", if fd { "ON" } else { "OFF" }), if fd { BtnKind::Primary } else { BtnKind::Secondary })
                                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                            let mut h = phoenix_darkcord::host().write();
                                            let next = !h.config().get_bool("FakeDeafenMute", "fakeDeafen", false);
                                            h.config_mut().set_value("FakeDeafenMute", "fakeDeafen", serde_json::json!(next));
                                            let _ = h.save_config();
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    compact_btn("dc-cfg-ctx", format!("contextMenuExtras: {}", if ctx_ext { "ON" } else { "OFF" }), if ctx_ext { BtnKind::Primary } else { BtnKind::Secondary })
                                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                            let mut h = phoenix_darkcord::host().write();
                                            let next = !h.config().get_bool("FakeDeafenMute", "enableContextMenuExtras", true);
                                            h.config_mut().set_value("FakeDeafenMute", "enableContextMenuExtras", serde_json::json!(next));
                                            let _ = h.save_config();
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    compact_btn("dc-cfg-badges", format!("voiceBadges: {}", if badges { "ON" } else { "OFF" }), if badges { BtnKind::Primary } else { BtnKind::Secondary })
                                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                            let mut h = phoenix_darkcord::host().write();
                                            let next = !h.config().get_bool("FakeDeafenMute", "enableVoiceBadges", true);
                                            h.config_mut().set_value("FakeDeafenMute", "enableVoiceBadges", serde_json::json!(next));
                                            let _ = h.save_config();
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    compact_btn("dc-cfg-music", format!("musicNotifs: {}", if music { "ON" } else { "OFF" }), if music { BtnKind::Primary } else { BtnKind::Secondary })
                                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                            let mut h = phoenix_darkcord::host().write();
                                            let next = !h.config().get_bool("FakeDeafenMute", "enableMusicNotifications", false);
                                            h.config_mut().set_value("FakeDeafenMute", "enableMusicNotifications", serde_json::json!(next));
                                            let _ = h.save_config();
                                            cx.notify();
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .gap_1()
                                .child(
                                    compact_btn("dc-cfg-fmcol", format!("fakeMuteColor: {fm_col}"), BtnKind::Secondary)
                                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                            let mut h = phoenix_darkcord::host().write();
                                            let cur = h.config().get_str("FakeDeafenMute", "fakeMuteColor", "#f04747");
                                            let next = match cur.as_str() { "#f04747" => "#faa61a", "#faa61a" => "#7c3aed", "#7c3aed" => "#43b581", _ => "#f04747" };
                                            h.config_mut().set_value("FakeDeafenMute", "fakeMuteColor", serde_json::json!(next));
                                            let _ = h.save_config();
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    compact_btn("dc-cfg-fdcol", format!("fakeDeafenColor: {fd_col}"), BtnKind::Secondary)
                                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                            let mut h = phoenix_darkcord::host().write();
                                            let cur = h.config().get_str("FakeDeafenMute", "fakeDeafenColor", "#faa61a");
                                            let next = match cur.as_str() { "#faa61a" => "#f04747", "#f04747" => "#7c3aed", "#7c3aed" => "#43b581", _ => "#faa61a" };
                                            h.config_mut().set_value("FakeDeafenMute", "fakeDeafenColor", serde_json::json!(next));
                                            let _ = h.save_config();
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    compact_btn("dc-cfg-vemoji", format!("badgeEmoji: {badge_emoji}"), BtnKind::Secondary)
                                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                            let mut h = phoenix_darkcord::host().write();
                                            let cur = h.config().get_str("FakeDeafenMute", "voiceBadgeEmoji", "🔊");
                                            let next = match cur.as_str() { "🔊" => "🎙", "🎙" => "🎧", "🎧" => "🔇", "🔇" => "👻", "👻" => "⚡", "⚡" => "💜", "💜" => "🔥", _ => "🔊" };
                                            h.config_mut().set_value("FakeDeafenMute", "voiceBadgeEmoji", serde_json::json!(next));
                                            let _ = h.save_config();
                                            cx.notify();
                                        })),
                                )
                                .child({
                                    let rm = phoenix_darkcord::host().read().config().get_str("FakeDeafenMute", "realMuteColor", "#ed4245");
                                    compact_btn("dc-cfg-rmcol", format!("realMuteColor: {rm}"), BtnKind::Secondary)
                                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                            let mut h = phoenix_darkcord::host().write();
                                            let cur = h.config().get_str("FakeDeafenMute", "realMuteColor", "#ed4245");
                                            let next = match cur.as_str() { "#ed4245" => "#f04747", "#f04747" => "#faa61a", _ => "#ed4245" };
                                            h.config_mut().set_value("FakeDeafenMute", "realMuteColor", serde_json::json!(next));
                                            let _ = h.save_config();
                                            cx.notify();
                                        }))
                                })
                                .child({
                                    let rd = phoenix_darkcord::host().read().config().get_str("FakeDeafenMute", "realDeafenColor", "#faa61a");
                                    compact_btn("dc-cfg-rdcol", format!("realDeafenColor: {rd}"), BtnKind::Secondary)
                                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                            let mut h = phoenix_darkcord::host().write();
                                            let cur = h.config().get_str("FakeDeafenMute", "realDeafenColor", "#faa61a");
                                            let next = match cur.as_str() { "#faa61a" => "#ed4245", "#ed4245" => "#7c3aed", _ => "#faa61a" };
                                            h.config_mut().set_value("FakeDeafenMute", "realDeafenColor", serde_json::json!(next));
                                            let _ = h.save_config();
                                            cx.notify();
                                        }))
                                })
                                .child({
                                    let vb = phoenix_darkcord::host().read().config().get_str("FakeDeafenMute", "voiceBadgeColor", "#5865F2");
                                    compact_btn("dc-cfg-vbcol", format!("voiceBadgeColor: {vb}"), BtnKind::Secondary)
                                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                            let mut h = phoenix_darkcord::host().write();
                                            let cur = h.config().get_str("FakeDeafenMute", "voiceBadgeColor", "#5865F2");
                                            let next = match cur.as_str() { "#5865F2" => "#23a55a", "#23a55a" => "#7c3aed", "#7c3aed" => "#f04747", "#f04747" => "#faa61a", "#faa61a" => "#eb459e", "#eb459e" => "#00b0f4", _ => "#5865F2" };
                                            h.config_mut().set_value("FakeDeafenMute", "voiceBadgeColor", serde_json::json!(next));
                                            let _ = h.save_config();
                                            cx.notify();
                                        }))
                                })
                                .child({
                                    let vs = phoenix_darkcord::host().read().config().get_str("FakeDeafenMute", "voiceBadgeStyle", "pill");
                                    compact_btn("dc-cfg-vbstyle", format!("badgeStyle: {vs}"), BtnKind::Secondary)
                                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                            let mut h = phoenix_darkcord::host().write();
                                            let cur = h.config().get_str("FakeDeafenMute", "voiceBadgeStyle", "pill");
                                            let next = match cur.as_str() { "pill" => "dot", "dot" => "icon", _ => "pill" };
                                            h.config_mut().set_value("FakeDeafenMute", "voiceBadgeStyle", serde_json::json!(next));
                                            let _ = h.save_config();
                                            cx.notify();
                                        }))
                                })
                                .child({
                                    let vsc = phoenix_darkcord::host().read().config().get_bool("FakeDeafenMute", "voiceBadgeShowChannel", false);
                                    compact_btn("dc-cfg-vbch", format!("badgeShowChannel: {}", if vsc { "ON" } else { "OFF" }), if vsc { BtnKind::Primary } else { BtnKind::Secondary })
                                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                            let mut h = phoenix_darkcord::host().write();
                                            let next = !h.config().get_bool("FakeDeafenMute", "voiceBadgeShowChannel", false);
                                            h.config_mut().set_value("FakeDeafenMute", "voiceBadgeShowChannel", serde_json::json!(next));
                                            let _ = h.save_config();
                                            cx.notify();
                                        }))
                                }),
                        )
                        .child({
                            let entries = phoenix_darkcord::list_music_notifs(phoenix_darkcord::host().read().config());
                            let active_count = entries.iter().filter(|(_, en, _)| *en).count();
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(text_muted)
                                        .child(format!("Music Notifications: {active_count} active / {} saved (right-click user -> Enable Music Notifications)", entries.len())),
                                )
                                .child(
                                    compact_btn("dc-cfg-mn-clear", "Clear All Music Notifs", BtnKind::CriticalSecondary)
                                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                            let mut h = phoenix_darkcord::host().write();
                                            phoenix_darkcord::clear_music_notifs(h.config_mut());
                                            let _ = h.save_config();
                                            phoenix_darkcord::log::plugin("FakeDeafenMute", "Cleared all music notifications");
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    compact_btn("dc-cfg-mn-stop", "Stop Audio", BtnKind::Secondary)
                                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                            phoenix_darkcord::stop_music_playback();
                                            cx.notify();
                                        })),
                                )
                        }),
                );
            } else if sel_id == "bigFileUpload" {
                let (up, auto_send, lb_time, resp_type) = {
                    let h = phoenix_darkcord::host().read();
                    let c = h.config();
                    (
                        c.get_str("bigFileUpload", "fileUploader", "Catbox"),
                        c.get_str("bigFileUpload", "autoSend", "No"),
                        c.get_str("bigFileUpload", "litterboxTime", "24h"),
                        c.get_str("bigFileUpload", "customUploaderResponseType", "Text"),
                    )
                };
                panel = panel.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_1()
                        .child(
                            compact_btn("dc-cfg-uploader", format!("fileUploader: {up}"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_str("bigFileUpload", "fileUploader", "Catbox");
                                    let next = match cur.as_str() { "Catbox" => "Litterbox", "Litterbox" => "Gofile", "Gofile" => "Custom", _ => "Catbox" };
                                    h.config_mut().set_value("bigFileUpload", "fileUploader", serde_json::json!(next));
                                    h.config_mut().set_value("bigFileUpload", "uploader", serde_json::json!(next.to_ascii_lowercase()));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-autosend", format!("autoSend: {auto_send}"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_str("bigFileUpload", "autoSend", "No");
                                    let next = if cur == "Yes" { "No" } else { "Yes" };
                                    h.config_mut().set_value("bigFileUpload", "autoSend", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-lbtime", format!("litterboxTime: {lb_time}"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_str("bigFileUpload", "litterboxTime", "24h");
                                    let next = match cur.as_str() { "1h" => "12h", "12h" => "24h", "24h" => "72h", _ => "1h" };
                                    h.config_mut().set_value("bigFileUpload", "litterboxTime", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-resptype", format!("responseType: {resp_type}"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_str("bigFileUpload", "customUploaderResponseType", "Text");
                                    let next = if cur == "JSON" { "Text" } else { "JSON" };
                                    h.config_mut().set_value("bigFileUpload", "customUploaderResponseType", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child({
                            let h = phoenix_darkcord::host().read();
                            let c = h.config();
                            let gft = if c.get_str("bigFileUpload", "gofileToken", "").is_empty() { "empty" } else { "set" };
                            let cbh = if c.get_str("bigFileUpload", "catboxUserHash", "").is_empty() { "empty" } else { "set" };
                            let cname = c.get_str("bigFileUpload", "customUploaderName", "");
                            let creq = c.get_str("bigFileUpload", "customUploaderRequestURL", "");
                            let cform = c.get_str("bigFileUpload", "customUploaderFileFormName", "file");
                            let curl = c.get_str("bigFileUpload", "customUploaderURL", "");
                            let cthumb = c.get_str("bigFileUpload", "customUploaderThumbnailURL", "");
                            let chdr = c.get_str("bigFileUpload", "customUploaderHeaders", "");
                            let cargs = c.get_str("bigFileUpload", "customUploaderArgs", "");
                            div().flex().flex_col().gap_1()
                                .child(div().text_xs().text_color(text_primary).child("Custom Uploader Settings (customSettings)"))
                                .child(div().text_xs().text_color(text_muted).child(format!(
                                "gofileToken: {gft} | catboxUserHash: {cbh} | customUploaderName: {} | customUploaderRequestURL: {} | customUploaderFileFormName: {cform} | customUploaderURL: {} | customUploaderThumbnailURL: {} | customUploaderHeaders: {} | customUploaderArgs: {}",
                                if cname.is_empty() { "unset" } else { &cname },
                                if creq.is_empty() { "unset" } else { "set" },
                                if curl.is_empty() { "unset" } else { "set" },
                                if cthumb.is_empty() { "unset" } else { "set" },
                                if chdr.is_empty() { "unset" } else { "set" },
                                if cargs.is_empty() { "unset" } else { "set" },
                            )))
                        }),
                );
            } else if sel_id == "fakeFriends" {
                let ff_count = phoenix_darkcord::plugins::hooks::FakeFriendsPlugin::list().len();
                panel = panel.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_1()
                        .child(
                            compact_btn("dc-cfg-ff-log", format!("View Simulated Friends ({ff_count})"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let list = phoenix_darkcord::plugins::hooks::FakeFriendsPlugin::list();
                                    phoenix_darkcord::log::info("fakeFriends", format!("Simulated friends ({}): {:?}", list.len(), list));
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-ff-clear", "Clear Simulated Friends", BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    phoenix_darkcord::plugins::hooks::FakeFriendsPlugin::clear();
                                    phoenix_darkcord::log::plugin("fakeFriends", "Cleared simulated friends list");
                                    cx.notify();
                                })),
                        ),
                );
            } else if sel_id == "showID" {
                let (in_chat, fmt) = {
                    let h = phoenix_darkcord::host().read();
                    let c = h.config();
                    (
                        c.get_bool("showID", "showInChat", true),
                        c.get_str("showID", "format", "[id]"),
                    )
                };
                panel = panel.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_1()
                        .child(
                            compact_btn("dc-cfg-sid-chat", format!("showInChat: {}", if in_chat { "ON" } else { "OFF" }), if in_chat { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("showID", "showInChat", true);
                                    h.config_mut().set_value("showID", "showInChat", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-sid-fmt", format!("format: {fmt}"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_str("showID", "format", "[id]");
                                    let next = match cur.as_str() { "[id]" => "(id)", "(id)" => "• id", _ => "[id]" };
                                    h.config_mut().set_value("showID", "format", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        ),
                );
            } else if sel_id == "stalker" {
                let keys: &[(&'static str, bool)] = &[
                    ("notifyCallJoin", true),
                    ("notifyCallLeave", true),
                    ("notifyOnline", true),
                    ("notifyOffline", true),
                    ("notifyDnd", false),
                    ("notifyIdle", false),
                    ("logMessages", true),
                    ("logVoiceStateChanges", true),
                    ("enableLogging", true),
                ];
                let mut row = div().flex().flex_row().flex_wrap().gap_1();
                for &(k, def) in keys {
                    let cur = phoenix_darkcord::host().read().config().get_bool("stalker", k, def);
                    row = row.child(
                        compact_btn(SharedString::from(format!("dc-cfg-stk-{k}")), format!("{k}: {}", if cur { "ON" } else { "OFF" }), if cur { BtnKind::Primary } else { BtnKind::Secondary })
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let next = !h.config().get_bool("stalker", k, def);
                                h.config_mut().set_value("stalker", k, serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    );
                }
                for (k, def) in [
                    ("stalkContext", true),
                    ("notifyGoOnline", true),
                    ("logMessagePreview", true),
                    ("logActivities", true),
                    ("notifyActivities", false),
                    ("logCustomStatus", true),
                    ("logClientStatus", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("stalker", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-stk2-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Primary } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("stalker", k, def);
                            h.config_mut().set_value("stalker", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let stk_targets = phoenix_darkcord::host().read().config().get_string_list("stalker", "targets").len();
                row = row.child(div().text_xs().text_color(text_muted).child(format!("targets: {stk_targets}")));
                row = row.child(
                    compact_btn("dc-cfg-stk-open", "openStalkingFolder", BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            phoenix_darkcord::open_stalker_folder();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "messageLoggerEnhanced" {
                let edit_count = phoenix_darkcord::plugins::hooks::MessageLoggerEnhancedPlugin::total_entries();
                let keys: &[(&'static str, bool)] = &[
                    ("saveMessages", true),
                    ("saveImages", true),
                    ("sortNewest", true),
                    ("cacheMessagesFromServers", true),
                    ("ignoreBots", true),
                    ("ignoreWebhooks", true),
                    ("ignoreSelf", false),
                    ("ignoreMutedGuilds", false),
                    ("alwaysLogDirectMessages", true),
                    ("alwaysLogCurrentChannel", true),
                    ("ShowLogsButton", true),
                    ("ShowWhereMessageIsFrom", true),
                ];
                let mut row = div().flex().flex_row().flex_wrap().gap_1();
                for &(k, def) in keys {
                    let cur = phoenix_darkcord::host().read().config().get_bool("messageLoggerEnhanced", k, def);
                    row = row.child(
                        compact_btn(SharedString::from(format!("dc-cfg-mle-{k}")), format!("{k}: {}", if cur { "ON" } else { "OFF" }), if cur { BtnKind::Primary } else { BtnKind::Secondary })
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let next = !h.config().get_bool("messageLoggerEnhanced", k, def);
                                h.config_mut().set_value("messageLoggerEnhanced", k, serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    );
                }
                row = row.child(
                    compact_btn("dc-cfg-mle-dump", format!("View Logged Edits ({edit_count})"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let recent = phoenix_darkcord::plugins::hooks::MessageLoggerEnhancedPlugin::recent_edits(25);
                            if recent.is_empty() {
                                phoenix_darkcord::log::info("messageLoggerEnhanced", "No logged edits recorded yet.");
                            } else {
                                for e in recent {
                                    phoenix_darkcord::log::info("messageLoggerEnhanced", format!("ch={} msg={}: {:?} -> {:?}", e.channel_id, e.message_id, e.previous_content, e.new_content));
                                }
                            }
                            cx.notify();
                        })),
                );
                for (k, def) in [
                    ("ignoreMutedCategories", false),
                    ("ignoreMutedChannels", false),
                    ("permanentlyRemoveLogByDefault", false),
                    ("hideMessageFromMessageLoggers", false),
                    ("hideMessageFromMessageLoggersDeletedMessage", false),
                    ("preserveCurrentChannel", true),
                    ("clearLogsOnRestart", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("messageLoggerEnhanced", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-mle2-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Primary } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("messageLoggerEnhanced", k, def);
                            h.config_mut().set_value("messageLoggerEnhanced", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                for (k, def, opts) in [
                    ("messagesToDisplayAtOnceInLogs", 100usize, [50usize, 100, 200, 500]),
                    ("messageLimit", 200usize, [100usize, 200, 500, 1000]),
                    ("attachmentSizeLimitInMegabytes", 12usize, [5usize, 12, 25, 50]),
                    ("cacheLimit", 1000usize, [250usize, 500, 1000, 2500]),
                    ("timeBasedCleanupMinutes", 0usize, [0usize, 30, 60, 180]),
                ] {
                    let cur = phoenix_darkcord::host().read().config().get_usize("messageLoggerEnhanced", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-mle-num-{k}")),
                            format!("{k}: {cur}"),
                            BtnKind::Secondary,
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let c_val = h.config().get_usize("messageLoggerEnhanced", k, def);
                            let idx_now = opts.iter().position(|&v| v == c_val).unwrap_or(0);
                            let next = opts[(idx_now + 1) % opts.len()];
                            h.config_mut().set_value("messageLoggerEnhanced", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let (ext, wl, bl, icd, ld) = {
                    let h = phoenix_darkcord::host().read();
                    let c = h.config();
                    (
                        c.get_str("messageLoggerEnhanced", "attachmentFileExtensions", "png,jpg,jpeg,gif,webp,mp4,webm"),
                        c.get_str("messageLoggerEnhanced", "whitelistedIds", ""),
                        c.get_str("messageLoggerEnhanced", "blacklistedIds", ""),
                        c.get_str("messageLoggerEnhanced", "imageCacheDir", ""),
                        c.get_str("messageLoggerEnhanced", "logsDir", ""),
                    )
                };
                row = row.child(div().text_xs().text_color(text_muted).child(format!(
                    "attachmentFileExtensions: {ext} | whitelistedIds: {} | blacklistedIds: {} | imageCacheDir: {} | logsDir: {}",
                    if wl.is_empty() { "empty" } else { "set" },
                    if bl.is_empty() { "empty" } else { "set" },
                    if icd.is_empty() { "default" } else { "custom" },
                    if ld.is_empty() { "default" } else { "custom" },
                )));
                row = row
                    .child(
                        compact_btn("dc-cfg-mle-openlogs", "openLogs", BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                phoenix_darkcord::open_message_logs_folder();
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn("dc-cfg-mle-openimg", "openImageCacheFolder", BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                phoenix_darkcord::open_image_cache_folder();
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn("dc-cfg-mle-export", "exportLogs", BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let _ = phoenix_darkcord::export_message_logs_json();
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn("dc-cfg-mle-import", "importLogs", BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                phoenix_darkcord::open_message_logs_folder();
                                phoenix_darkcord::log::plugin("messageLoggerEnhanced", "importLogs -> opened logs folder");
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn("dc-cfg-mle-clear", "clearLogs", BtnKind::CriticalSecondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                phoenix_darkcord::clear_message_logs();
                                cx.notify();
                            })),
                    );
                panel = panel.child(row);
            } else if sel_id == "silentDelete" {
                let (supp, del_orig, delay, repl) = {
                    let h = phoenix_darkcord::host().read();
                    let c = h.config();
                    (
                        c.get_bool("silentDelete", "suppressNotifications", false),
                        c.get_bool("silentDelete", "deleteOriginal", true),
                        c.get_usize("silentDelete", "deleteDelay", 500),
                        c.get_str("silentDelete", "replacementText", "_ _"),
                    )
                };
                panel = panel.child(
                    div().flex().flex_row().flex_wrap().gap_1()
                        .child(compact_btn("dc-cfg-sdel-supp", format!("suppressNotifications: {}", if supp { "ON" } else { "OFF" }), if supp { BtnKind::Primary } else { BtnKind::Secondary })
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let next = !h.config().get_bool("silentDelete", "suppressNotifications", false);
                                h.config_mut().set_value("silentDelete", "suppressNotifications", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })))
                        .child(compact_btn("dc-cfg-sdel-orig", format!("deleteOriginal: {}", if del_orig { "ON" } else { "OFF" }), if del_orig { BtnKind::Primary } else { BtnKind::Secondary })
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let next = !h.config().get_bool("silentDelete", "deleteOriginal", true);
                                h.config_mut().set_value("silentDelete", "deleteOriginal", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })))
                        .child(compact_btn("dc-cfg-sdel-delay", format!("deleteDelay: {delay}ms"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_usize("silentDelete", "deleteDelay", 500);
                                let next = match cur { 0 => 250, 250 => 500, 500 => 1000, 1000 => 2000, _ => 0 };
                                h.config_mut().set_value("silentDelete", "deleteDelay", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })))
                        .child(compact_btn("dc-cfg-sdel-repl", format!("replacementText: {repl}"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_str("silentDelete", "replacementText", "_ _");
                                let next = match cur.as_str() { "_ _" => "[deleted]", "[deleted]" => "\u{200B}", _ => "_ _" };
                                h.config_mut().set_value("silentDelete", "replacementText", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })))
                        .child({
                            let pi = phoenix_darkcord::host().read().config().get_usize("silentDelete", "purgeInterval", 10);
                            compact_btn("dc-cfg-sd-pi", format!("purgeInterval: {pi}m"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_usize("silentDelete", "purgeInterval", 10);
                                    let next = match cur { 5 => 10, 10 => 30, 30 => 60, _ => 5 };
                                    h.config_mut().set_value("silentDelete", "purgeInterval", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                }))
                        }),
                );
            } else if sel_id == "silentEdit" {
                let (del_orig, supp, delay) = {
                    let h = phoenix_darkcord::host().read();
                    let c = h.config();
                    (
                        c.get_bool("silentEdit", "deleteOriginalMessage", true),
                        c.get_bool("silentEdit", "suppressNotifications", false),
                        c.get_usize("silentEdit", "deleteDelay", 500),
                    )
                };
                panel = panel.child(
                    div().flex().flex_row().flex_wrap().gap_1()
                        .child(compact_btn("dc-cfg-sedit-orig", format!("deleteOriginalMessage: {}", if del_orig { "ON" } else { "OFF" }), if del_orig { BtnKind::Primary } else { BtnKind::Secondary })
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let next = !h.config().get_bool("silentEdit", "deleteOriginalMessage", true);
                                h.config_mut().set_value("silentEdit", "deleteOriginalMessage", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })))
                        .child(compact_btn("dc-cfg-sedit-supp", format!("suppressNotifications: {}", if supp { "ON" } else { "OFF" }), if supp { BtnKind::Primary } else { BtnKind::Secondary })
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let next = !h.config().get_bool("silentEdit", "suppressNotifications", false);
                                h.config_mut().set_value("silentEdit", "suppressNotifications", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })))
                        .child(compact_btn("dc-cfg-sedit-delay", format!("deleteDelay: {delay}ms"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_usize("silentEdit", "deleteDelay", 500);
                                let next = match cur { 0 => 250, 250 => 500, 500 => 1000, 1000 => 2000, _ => 0 };
                                h.config_mut().set_value("silentEdit", "deleteDelay", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            }))),
                );
            } else if sel_id == "previewMessage" {
                let (live_prev, fmt) = {
                    let h = phoenix_darkcord::host().read();
                    let c = h.config();
                    (
                        c.get_bool("previewMessage", "livePreview", true),
                        c.get_str("previewMessage", "previewFormat", "rendered"),
                    )
                };
                panel = panel.child(
                    div().flex().flex_row().flex_wrap().gap_1()
                        .child(compact_btn("dc-cfg-pm-live", format!("livePreview: {}", if live_prev { "ON" } else { "OFF" }), if live_prev { BtnKind::Primary } else { BtnKind::Secondary })
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let next = !h.config().get_bool("previewMessage", "livePreview", true);
                                h.config_mut().set_value("previewMessage", "livePreview", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })))
                        .child(compact_btn("dc-cfg-pm-fmt", format!("previewFormat: {fmt}"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_str("previewMessage", "previewFormat", "rendered");
                                let next = if cur == "raw" { "rendered" } else { "raw" };
                                h.config_mut().set_value("previewMessage", "previewFormat", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            }))),
                );
            } else if sel_id == "selfDestruct" {
                let (active, delay_secs, custom_delay) = {
                    let h = phoenix_darkcord::host().read();
                    let c = h.config();
                    let active = c.get_bool("selfDestruct", "active", false);
                    let delay_secs = phoenix_darkcord::plugins::darko::SelfDestructPlugin::effective_delay_secs(c);
                    let custom_delay = c.get_str("selfDestruct", "customDelay", "");
                    (active, delay_secs, custom_delay)
                };
                let delay_label = if delay_secs >= 60.0 {
                    let m = (delay_secs / 60.0).floor() as u64;
                    let s = ((delay_secs % 60.0) * 10.0).round() / 10.0;
                    if s > 0.0 { format!("{m}m{s}s") } else { format!("{m}m") }
                } else {
                    let r = (delay_secs * 10.0).round() / 10.0;
                    if (r - r.floor()).abs() < 0.001 { format!("{}s", r as u64) } else { format!("{r:.1}s") }
                };
                let mut col = div().flex().flex_col().gap_1();
                let mut row = div().flex().flex_row().flex_wrap().gap_1()
                    .child(compact_btn("dc-cfg-sd-act", format!("active: {}", if active { "ON" } else { "OFF" }), if active { BtnKind::Primary } else { BtnKind::Secondary })
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("selfDestruct", "active", false);
                            h.config_mut().set_value("selfDestruct", "active", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })))
                    .child(compact_btn("dc-cfg-sd-delay", format!("delay: {delay_label} (cycle)"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let markers: &[f64] = &[0.5, 1.0, 2.0, 3.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0];
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_value("selfDestruct", "delay").and_then(|v| v.as_f64()).unwrap_or(30.0);
                            let idx = markers.iter().position(|&m| (m - cur).abs() < 0.01).unwrap_or(0);
                            let next = markers[(idx + 1) % markers.len()];
                            h.config_mut().set_value("selfDestruct", "delay", serde_json::json!(next));
                            h.config_mut().set_value("selfDestruct", "customDelay", serde_json::json!(""));
                            let _ = h.save_config();
                            cx.notify();
                        })));
                let mut presets = div().flex().flex_row().flex_wrap().gap_1();
                for &(val, lbl) in &[(0.5_f64, "0.5s"), (1.0, "1s"), (2.0, "2s"), (3.0, "3s"), (5.0, "5s"), (10.0, "10s"), (30.0, "30s"), (60.0, "1m"), (300.0, "5m"), (600.0, "10m")] {
                    let is_sel = custom_delay.trim().is_empty() && (delay_secs - val).abs() < 0.05;
                    presets = presets.child(
                        compact_btn(SharedString::from(format!("dc-cfg-sd-p-{lbl}")), lbl.to_string(), if is_sel { BtnKind::Primary } else { BtnKind::Secondary })
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                h.config_mut().set_value("selfDestruct", "delay", serde_json::json!(val));
                                h.config_mut().set_value("selfDestruct", "customDelay", serde_json::json!(""));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    );
                }
                row = row.child(compact_btn(
                    "dc-cfg-sd-custom-clear",
                    if custom_delay.trim().is_empty() { "customDelay: none".to_string() } else { format!("customDelay: {}s (clear)", custom_delay.trim()) },
                    BtnKind::Secondary,
                ).on_click(cx.listener(move |_this, _ev, _w, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    h.config_mut().set_value("selfDestruct", "customDelay", serde_json::json!(""));
                    let _ = h.save_config();
                    cx.notify();
                })));
                col = col.child(row).child(presets);
                panel = panel.child(col);
            } else if sel_id == "messageCleaner" {
                let delay_ms = phoenix_darkcord::plugins::wave2_batch3::MessageCleanerPlugin::delete_delay_ms(
                    phoenix_darkcord::host().read().config(),
                );
                let opts: &[(u64, &'static str)] = &[
                    (800, "0.8s (Default)"),
                    (1200, "1.2s"),
                    (1500, "1.5s"),
                    (2000, "2s"),
                    (3000, "3s"),
                    (5000, "5s"),
                    (10000, "10s"),
                    (15000, "15s"),
                    (30000, "30s"),
                ];
                let mut col = div().flex().flex_col().gap_1();
                col = col.child(div().text_xs().text_color(text_muted).child(format!("Delete Delay: {}ms", delay_ms)));
                let mut row = div().flex().flex_row().flex_wrap().gap_1();
                for &(ms, lbl) in opts {
                    let is_sel = delay_ms == ms;
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-mc-delay-{ms}")),
                            lbl.to_string(),
                            if is_sel { BtnKind::Primary } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            h.config_mut().set_value("messageCleaner", "deleteDelayMs", serde_json::json!(ms));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                col = col.child(row);
                panel = panel.child(col);
            } else if sel_id == "Surveillance" {
                let keys: &[(&'static str, bool)] = &[
                    ("logMessages", true),
                    ("captureMessageContent", true),
                    ("logMessageChanges", true),
                    ("logTyping", true),
                    ("logStatus", true),
                    ("logVoice", true),
                    ("notifyEvents", true),
                    ("trackSelf", false),
                    ("ignoreBots", true),
                ];
                let mut row = div().flex().flex_row().flex_wrap().gap_1();
                for &(k, def) in keys {
                    let cur = phoenix_darkcord::host().read().config().get_bool("Surveillance", k, def);
                    row = row.child(
                        compact_btn(SharedString::from(format!("dc-cfg-srv-{k}")), format!("{k}: {}", if cur { "ON" } else { "OFF" }), if cur { BtnKind::Primary } else { BtnKind::Secondary })
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let next = !h.config().get_bool("Surveillance", k, def);
                                h.config_mut().set_value("Surveillance", k, serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    );
                }
                for (k, def) in [
                    ("addContextMenu", true),
                    ("logReactions", true),
                    ("logActivities", true),
                    ("logMemberUpdates", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("Surveillance", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-srv2-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Primary } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("Surveillance", k, def);
                            h.config_mut().set_value("Surveillance", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let me = phoenix_darkcord::host().read().config().get_usize("Surveillance", "maxEvents", 500);
                let t_n = phoenix_darkcord::host().read().config().get_string_list("Surveillance", "targets").len();
                let st_n = phoenix_darkcord::host().read().config().get_string_list("Surveillance", "serverTargets").len();
                row = row
                    .child(
                        compact_btn("dc-cfg-srv-maxev", format!("maxEvents: {me}"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_usize("Surveillance", "maxEvents", 500);
                                let next = match cur { 100 => 250, 250 => 500, 500 => 1000, _ => 100 };
                                h.config_mut().set_value("Surveillance", "maxEvents", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(div().text_xs().text_color(text_muted).child(format!("targets: {t_n} | serverTargets: {st_n}")));
                panel = panel.child(row);
            } else if sel_id == "darkosLinkChecker" {
                let (vt, follow_r, has_key) = {
                    let h = phoenix_darkcord::host().read();
                    let c = h.config();
                    (
                        c.get_bool("darkosLinkChecker", "autoOpenVirusTotal", false),
                        c.get_bool("darkosLinkChecker", "followRedirects", true),
                        !c.get_str("darkosLinkChecker", "virusTotalApiKey", "").is_empty(),
                    )
                };
                panel = panel.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_1()
                        .child(
                            compact_btn(
                                "dc-cfg-vt",
                                format!("autoOpenVirusTotal: {}", if vt { "ON" } else { "OFF" }),
                                if vt { BtnKind::Primary } else { BtnKind::Secondary },
                            )
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let next = !h.config().get_bool("darkosLinkChecker", "autoOpenVirusTotal", false);
                                h.config_mut().set_value("darkosLinkChecker", "autoOpenVirusTotal", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                        )
                        .child(
                            compact_btn(
                                "dc-cfg-dlc-red",
                                format!("followRedirects: {}", if follow_r { "ON" } else { "OFF" }),
                                if follow_r { BtnKind::Primary } else { BtnKind::Secondary },
                            )
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let next = !h.config().get_bool("darkosLinkChecker", "followRedirects", true);
                                h.config_mut().set_value("darkosLinkChecker", "followRedirects", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                        )
                        .child(
                            compact_btn("dc-cfg-dlc-clr", "clearAllFlagged", BtnKind::CriticalSecondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    phoenix_darkcord::log::plugin("darkosLinkChecker", "cleared flagged links cache");
                                    cx.notify();
                                })),
                        )
                        .child(div().text_xs().text_color(text_muted).child(format!("virusTotalApiKey: {}", if has_key { "set" } else { "empty (optional)" }))),
                );
            } else if sel_id == "VolumeBooster" {
                let pct = phoenix_darkcord::host().read().config().get_usize("VolumeBooster", "multiplier", 200);
                panel = panel.child(
                    compact_btn("dc-cfg-volpct", format!("multiplier: {pct}% (click to cycle)"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("VolumeBooster", "multiplier", 200);
                            let next = match cur {
                                100 => 150,
                                150 => 200,
                                200 => 300,
                                300 => 400,
                                _ => 100,
                            };
                            h.config_mut().set_value("VolumeBooster", "multiplier", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
            } else if sel_id == "voiceDictation" {
                let lang = phoenix_darkcord::host().read().config().get_str("voiceDictation", "language", "auto");
                panel = panel.child(
                    compact_btn("dc-cfg-vd-lang", format!("language: {lang} (click to cycle)"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("voiceDictation", "language", "auto");
                            let next = match cur.as_str() {
                                "auto" => "en",
                                "en" => "fr",
                                "fr" => "es",
                                "es" => "de",
                                _ => "auto",
                            };
                            h.config_mut().set_value("voiceDictation", "language", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let cs = phoenix_darkcord::host().read().config().get_usize("voiceDictation", "chunkSeconds", 5);
                panel = panel.child(
                    compact_btn("dc-cfg-vd-cs", format!("chunkSeconds: {cs}s"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("voiceDictation", "chunkSeconds", 5);
                            let next = match cur { 2 => 5, 5 => 10, 10 => 15, _ => 2 };
                            h.config_mut().set_value("voiceDictation", "chunkSeconds", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
            } else if sel_id == "voiceMessages" {
                let ns = phoenix_darkcord::host().read().config().get_bool("voiceMessages", "noiseSuppression", true);
                panel = panel.child(
                    compact_btn(
                        "dc-cfg-vm-ns",
                        format!("noiseSuppression: {}", if ns { "ON" } else { "OFF" }),
                        if ns { BtnKind::Primary } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("voiceMessages", "noiseSuppression", true);
                        h.config_mut().set_value("voiceMessages", "noiseSuppression", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                let ec = phoenix_darkcord::host().read().config().get_bool("voiceMessages", "echoCancellation", true);
                panel = panel.child(
                    compact_btn(
                        "dc-cfg-vm-ec",
                        format!("echoCancellation: {}", if ec { "ON" } else { "OFF" }),
                        if ec { BtnKind::Primary } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("voiceMessages", "echoCancellation", true);
                        h.config_mut().set_value("voiceMessages", "echoCancellation", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
            } else if sel_id == "soundcloudPlayer" {
                let (rich_p, dyn_island, show_ctrls, show_vol) = {
                    let h = phoenix_darkcord::host().read();
                    let c = h.config();
                    (
                        c.get_bool("soundcloudPlayer", "richPresence", true),
                        c.get_bool("soundcloudPlayer", "enableDynamicIsland", false),
                        c.get_bool("soundcloudPlayer", "showSoundCordControls", true),
                        c.get_bool("soundcloudPlayer", "showSoundCordVolume", true),
                    )
                };
                let sc = phoenix_darkcord::soundcord_state();
                let di_vis = phoenix_darkcord::soundcord_dynamic_island_visible(phoenix_darkcord::host().read().config());
                let sc_label = if sc.title.is_empty() {
                    format!("Player: {} | Vol: {}% | No track loaded", if sc.playing { "Playing" } else { "Paused" }, sc.volume)
                } else {
                    format!("Player: {} | Vol: {}% | {} — {}", if sc.playing { "Playing" } else { "Paused" }, sc.volume, sc.artist, sc.title)
                };
                panel = panel.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(div().text_xs().text_color(text_muted).child(format!("{sc_label} | Dynamic Island: {}", if di_vis { "active" } else { "idle" })))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .gap_1()
                                .child(
                                    compact_btn("dc-cfg-sc-play", if sc.playing { "Pause" } else { "Play" }, if sc.playing { BtnKind::Primary } else { BtnKind::Secondary })
                                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                            phoenix_darkcord::soundcord_toggle_play();
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    compact_btn("dc-cfg-sc-vol", format!("Volume: {}%", sc.volume), BtnKind::Secondary)
                                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                            let cur = phoenix_darkcord::soundcord_state().volume;
                                            let next = match cur {
                                                0 => 25,
                                                25 => 50,
                                                50 => 80,
                                                80 => 100,
                                                _ => 0,
                                            };
                                            phoenix_darkcord::soundcord_set_volume(next);
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    compact_btn("dc-cfg-sc-clear", "Clear Track", BtnKind::CriticalSecondary)
                                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                            phoenix_darkcord::soundcord_clear();
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    compact_btn("dc-cfg-sc-tools", "Auto-Install Media Tools", BtnKind::Secondary)
                                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                            phoenix_darkcord::ensure_media_tools_installed();
                                            cx.notify();
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .gap_1()
                                .child(
                                    compact_btn("dc-cfg-sc-rpc", format!("richPresence: {}", if rich_p { "ON" } else { "OFF" }), if rich_p { BtnKind::Primary } else { BtnKind::Secondary })
                                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                            let mut h = phoenix_darkcord::host().write();
                                            let next = !h.config().get_bool("soundcloudPlayer", "richPresence", true);
                                            h.config_mut().set_value("soundcloudPlayer", "richPresence", serde_json::json!(next));
                                            let _ = h.save_config();
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    compact_btn("dc-cfg-sc-island", format!("enableDynamicIsland: {}", if dyn_island { "ON" } else { "OFF" }), if dyn_island { BtnKind::Primary } else { BtnKind::Secondary })
                                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                            let mut h = phoenix_darkcord::host().write();
                                            let next = !h.config().get_bool("soundcloudPlayer", "enableDynamicIsland", false);
                                            h.config_mut().set_value("soundcloudPlayer", "enableDynamicIsland", serde_json::json!(next));
                                            let _ = h.save_config();
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    compact_btn("dc-cfg-sc-ctrls", format!("showSoundCordControls: {}", if show_ctrls { "ON" } else { "OFF" }), if show_ctrls { BtnKind::Primary } else { BtnKind::Secondary })
                                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                            let mut h = phoenix_darkcord::host().write();
                                            let next = !h.config().get_bool("soundcloudPlayer", "showSoundCordControls", true);
                                            h.config_mut().set_value("soundcloudPlayer", "showSoundCordControls", serde_json::json!(next));
                                            let _ = h.save_config();
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    compact_btn("dc-cfg-sc-svol", format!("showSoundCordVolume: {}", if show_vol { "ON" } else { "OFF" }), if show_vol { BtnKind::Primary } else { BtnKind::Secondary })
                                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                            let mut h = phoenix_darkcord::host().write();
                                            let next = !h.config().get_bool("soundcloudPlayer", "showSoundCordVolume", true);
                                            h.config_mut().set_value("soundcloudPlayer", "showSoundCordVolume", serde_json::json!(next));
                                            let _ = h.save_config();
                                            cx.notify();
                                        })),
                                ),
                        ),
                );
            } else if sel_id == "musicControls" {
                let (hover_c, note_icon, l_pos, l_prov, trans_to, l_conv, fallback_p, hide_toasts) = {
                    let h = phoenix_darkcord::host().read();
                    let c = h.config();
                    (
                        c.get_bool("musicControls", "hoverControls", false),
                        c.get_bool("musicControls", "showMusicNoteOnNoLyrics", true),
                        c.get_str("musicControls", "lyricsPosition", "below"),
                        c.get_str("musicControls", "lyricsProvider", "lrclib"),
                        c.get_str("musicControls", "translateTo", "none"),
                        c.get_str("musicControls", "lyricsConversion", "none"),
                        c.get_bool("musicControls", "fallbackProvider", true),
                        c.get_bool("musicControls", "showFailedToasts", false),
                    )
                };
                panel = panel.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().text_xs().text_color(text_primary).child("Lyrics Provider Settings (lyricsProviderSettings)"))
                        .child(div().text_xs().text_color(text_muted).child("Spotify Section (spotifySectionTitle) • Tidal Section (tdalSectionTitle)")),
                );
                panel = panel.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_1()
                        .child(
                            compact_btn("dc-cfg-mc-hover", format!("hoverControls: {}", if hover_c { "ON" } else { "OFF" }), if hover_c { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("musicControls", "hoverControls", false);
                                    h.config_mut().set_value("musicControls", "hoverControls", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-mc-note", format!("showMusicNoteOnNoLyrics: {}", if note_icon { "ON" } else { "OFF" }), if note_icon { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("musicControls", "showMusicNoteOnNoLyrics", true);
                                    h.config_mut().set_value("musicControls", "showMusicNoteOnNoLyrics", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-mc-pos", format!("lyricsPosition: {l_pos}"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_str("musicControls", "lyricsPosition", "below");
                                    let next = if cur == "below" { "above" } else { "below" };
                                    h.config_mut().set_value("musicControls", "lyricsPosition", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-mc-prov", format!("lyricsProvider: {l_prov}"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_str("musicControls", "lyricsProvider", "lrclib");
                                    let next = match cur.as_str() { "lrclib" => "spotify", "spotify" => "genius", _ => "lrclib" };
                                    h.config_mut().set_value("musicControls", "lyricsProvider", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-mc-trans", format!("translateTo: {trans_to}"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_str("musicControls", "translateTo", "none");
                                    let next = match cur.as_str() { "none" => "en", "en" => "fr", "fr" => "es", "es" => "de", _ => "none" };
                                    h.config_mut().set_value("musicControls", "translateTo", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-mc-conv", format!("lyricsConversion: {l_conv}"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_str("musicControls", "lyricsConversion", "none");
                                    let next = match cur.as_str() { "none" => "translate", "translate" => "romanize", _ => "none" };
                                    h.config_mut().set_value("musicControls", "lyricsConversion", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-mc-fb", format!("fallbackProvider: {}", if fallback_p { "ON" } else { "OFF" }), if fallback_p { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("musicControls", "fallbackProvider", true);
                                    h.config_mut().set_value("musicControls", "fallbackProvider", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-mc-toasts", format!("hideFailedToasts: {}", if hide_toasts { "ON" } else { "OFF" }), if hide_toasts { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("musicControls", "showFailedToasts", false);
                                    h.config_mut().set_value("musicControls", "showFailedToasts", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child({
                            let v = phoenix_darkcord::host().read().config().get_bool("musicControls", "showSpotifyControls", true);
                            compact_btn("dc-cfg-mc-spctrl", format!("showSpotifyControls: {}", if v { "ON" } else { "OFF" }), if v { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("musicControls", "showSpotifyControls", true);
                                    h.config_mut().set_value("musicControls", "showSpotifyControls", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                }))
                        })
                        .child({
                            let v = phoenix_darkcord::host().read().config().get_bool("musicControls", "showSpotifyLyrics", true);
                            compact_btn("dc-cfg-mc-splyr", format!("showSpotifyLyrics: {}", if v { "ON" } else { "OFF" }), if v { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("musicControls", "showSpotifyLyrics", true);
                                    h.config_mut().set_value("musicControls", "showSpotifyLyrics", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                }))
                        })
                        .child({
                            let v = phoenix_darkcord::host().read().config().get_bool("musicControls", "useSpotifyUris", false);
                            compact_btn("dc-cfg-mc-spuri", format!("useSpotifyUris: {}", if v { "ON" } else { "OFF" }), if v { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("musicControls", "useSpotifyUris", false);
                                    h.config_mut().set_value("musicControls", "useSpotifyUris", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                }))
                        })
                        .child({
                            let v = phoenix_darkcord::host().read().config().get_bool("musicControls", "previousButtonRestartsTrack", true);
                            compact_btn("dc-cfg-mc-prevrst", format!("previousButtonRestartsTrack: {}", if v { "ON" } else { "OFF" }), if v { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("musicControls", "previousButtonRestartsTrack", true);
                                    h.config_mut().set_value("musicControls", "previousButtonRestartsTrack", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                }))
                        })
                        .child({
                            let v = phoenix_darkcord::host().read().config().get_bool("musicControls", "showTidalControls", true);
                            compact_btn("dc-cfg-mc-tdctrl", format!("showTidalControls: {}", if v { "ON" } else { "OFF" }), if v { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("musicControls", "showTidalControls", true);
                                    h.config_mut().set_value("musicControls", "showTidalControls", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                }))
                        })
                        .child({
                            let v = phoenix_darkcord::host().read().config().get_bool("musicControls", "showTidalLyrics", true);
                            compact_btn("dc-cfg-mc-tdlyr", format!("showTidalLyrics: {}", if v { "ON" } else { "OFF" }), if v { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("musicControls", "showTidalLyrics", true);
                                    h.config_mut().set_value("musicControls", "showTidalLyrics", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                }))
                        })
                        .child({
                            let v = phoenix_darkcord::host().read().config().get_bool("musicControls", "installTidalWithWS", false);
                            compact_btn("dc-cfg-mc-tdws", format!("installTidalWithWS: {}", if v { "ON" } else { "OFF" }), if v { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("musicControls", "installTidalWithWS", false);
                                    h.config_mut().set_value("musicControls", "installTidalWithWS", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                }))
                        })
                        .child({
                            let d = phoenix_darkcord::host().read().config().get_usize("musicControls", "lyricDelay", 0);
                            compact_btn("dc-cfg-mc-delay", format!("lyricDelay: {d}ms"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_usize("musicControls", "lyricDelay", 0);
                                    let next = match cur { 0 => 250, 250 => 500, 500 => 1000, _ => 0 };
                                    h.config_mut().set_value("musicControls", "lyricDelay", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                }))
                        })
                        .child({
                            let api = phoenix_darkcord::host().read().config().get_str("musicControls", "spotifyLyricsApiUrl", "https://spotify-lyrics-api-pi.vercel.app");
                            let ws = phoenix_darkcord::host().read().config().get_str("musicControls", "websocketURL", "ws://127.0.0.1:2412");
                            div().text_xs().text_color(text_muted).child(format!("spotifyLyricsApiUrl: {api} | websocketURL: {ws}"))
                        })
                        .child(
                            compact_btn("dc-cfg-mc-purge", "purgeLyricsCache", BtnKind::CriticalSecondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    phoenix_darkcord::purge_lyrics_cache();
                                    cx.notify();
                                })),
                        ),
                );
            } else if sel_id == "pinDms" {
                let (order, can_col, collapsed) = {
                    let h = phoenix_darkcord::host().read();
                    let c = h.config();
                    (
                        c.get_str("pinDms", "pinOrder", "lastMessage"),
                        c.get_bool("pinDms", "canCollapseDmSection", false),
                        c.get_bool("pinDms", "dmSectionCollapsed", false),
                    )
                };
                let pinned_count = phoenix_darkcord::plugins::wave2_batch2::PinDmsPlugin::list().len();
                panel = panel.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_1()
                        .child(
                            compact_btn("dc-cfg-pd-order", format!("pinOrder: {order}"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_str("pinDms", "pinOrder", "lastMessage");
                                    let next = if cur == "lastMessage" { "custom" } else { "lastMessage" };
                                    h.config_mut().set_value("pinDms", "pinOrder", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-pd-cancol", format!("canCollapseDmSection: {}", if can_col { "ON" } else { "OFF" }), if can_col { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("pinDms", "canCollapseDmSection", false);
                                    h.config_mut().set_value("pinDms", "canCollapseDmSection", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-pd-col", format!("dmSectionCollapsed: {}", if collapsed { "ON" } else { "OFF" }), if collapsed { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("pinDms", "dmSectionCollapsed", false);
                                    h.config_mut().set_value("pinDms", "dmSectionCollapsed", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child({
                            let cats = phoenix_darkcord::host()
                                .read()
                                .config()
                                .get_value("pinDms", "userBasedCategoryList")
                                .and_then(|v| v.as_object())
                                .map(|m| m.len())
                                .unwrap_or(0);
                            div().text_xs().text_color(text_muted).child(format!("Pinned DMs: {pinned_count} | Categories (userBasedCategoryList): {cats}"))
                        }),
                );
            } else if sel_id == "autoReply" {
                let (active, mode, cooldown, mention, quote, ignore_bots) = {
                    let h = phoenix_darkcord::host().read();
                    let c = h.config();
                    (
                        c.get_bool("autoReply", "active", false),
                        c.get_str("autoReply", "replyMode", "random"),
                        c.get_usize("autoReply", "cooldown", 30),
                        c.get_bool("autoReply", "replyWithMention", false),
                        c.get_bool("autoReply", "replyAsQuote", true),
                        c.get_bool("autoReply", "ignoreBots", true),
                    )
                };
                panel = panel.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_1()
                        .child(
                            compact_btn("dc-cfg-ar-active", format!("active: {}", if active { "ON" } else { "OFF" }), if active { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("autoReply", "active", false);
                                    h.config_mut().set_value("autoReply", "active", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-ar-mode", format!("replyMode: {mode}"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_str("autoReply", "replyMode", "random");
                                    let next = match cur.as_str() { "random" => "sequential", "sequential" => "first", _ => "random" };
                                    h.config_mut().set_value("autoReply", "replyMode", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-ar-cd", format!("cooldown: {cooldown}s"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_usize("autoReply", "cooldown", 30);
                                    let next = match cur { 0 => 10, 10 => 30, 30 => 60, 60 => 120, 120 => 300, _ => 0 };
                                    h.config_mut().set_value("autoReply", "cooldown", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-ar-mention", format!("replyWithMention: {}", if mention { "ON" } else { "OFF" }), if mention { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("autoReply", "replyWithMention", false);
                                    h.config_mut().set_value("autoReply", "replyWithMention", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-ar-quote", format!("replyAsQuote: {}", if quote { "ON" } else { "OFF" }), if quote { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("autoReply", "replyAsQuote", true);
                                    h.config_mut().set_value("autoReply", "replyAsQuote", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-ar-bots", format!("ignoreBots: {}", if ignore_bots { "ON" } else { "OFF" }), if ignore_bots { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("autoReply", "ignoreBots", true);
                                    h.config_mut().set_value("autoReply", "ignoreBots", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child({
                            let mn = phoenix_darkcord::host().read().config().get_usize("autoReply", "minDelayMs", 500);
                            compact_btn("dc-cfg-ar-mind", format!("minDelayMs: {mn}"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_usize("autoReply", "minDelayMs", 500);
                                    let next = match cur { 0 => 500, 500 => 1000, 1000 => 2000, _ => 0 };
                                    h.config_mut().set_value("autoReply", "minDelayMs", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                }))
                        })
                        .child({
                            let mx = phoenix_darkcord::host().read().config().get_usize("autoReply", "maxDelayMs", 2000);
                            compact_btn("dc-cfg-ar-maxd", format!("maxDelayMs: {mx}"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_usize("autoReply", "maxDelayMs", 2000);
                                    let next = match cur { 1000 => 2000, 2000 => 4000, 4000 => 8000, _ => 1000 };
                                    h.config_mut().set_value("autoReply", "maxDelayMs", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                }))
                        }),
                );
            } else if sel_id == "autoResponder" {
                let (is_active, dmin, dmax) = {
                    let h = phoenix_darkcord::host().read();
                    let c = h.config();
                    (
                        c.get_bool("autoResponder", "isActive", false),
                        c.get_usize("autoResponder", "delayMin", 5),
                        c.get_usize("autoResponder", "delayMax", 12),
                    )
                };
                panel = panel.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_1()
                        .child(
                            compact_btn("dc-cfg-resp-active", format!("isActive: {}", if is_active { "ON" } else { "OFF" }), if is_active { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("autoResponder", "isActive", false);
                                    h.config_mut().set_value("autoResponder", "isActive", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-resp-dmin", format!("delayMin: {dmin}s"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_usize("autoResponder", "delayMin", 5);
                                    let next = match cur { 1 => 3, 3 => 5, 5 => 10, 10 => 15, _ => 1 };
                                    h.config_mut().set_value("autoResponder", "delayMin", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-resp-dmax", format!("delayMax: {dmax}s"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_usize("autoResponder", "delayMax", 12);
                                    let next = match cur { 5 => 8, 8 => 12, 12 => 20, 20 => 30, _ => 5 };
                                    h.config_mut().set_value("autoResponder", "delayMax", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child({
                            let h = phoenix_darkcord::host().read();
                            let c = h.config();
                            let pi = !c.get_str("autoResponder", "personalInfo", "").is_empty();
                            let ci = !c.get_str("autoResponder", "customInstructions", "").is_empty();
                            let bw = c.get_str("autoResponder", "blacklistedWords", "").split(',').filter(|s| !s.trim().is_empty()).count();
                            let bu = c.get_str("autoResponder", "blacklistedUsers", "").split(',').filter(|s| !s.trim().is_empty()).count();
                            div().text_xs().text_color(text_muted).child(format!(
                                "personalInfo: {} | customInstructions: {} | blacklistedWords: {bw} | blacklistedUsers: {bu}",
                                if pi { "set" } else { "empty" },
                                if ci { "set" } else { "empty" }
                            ))
                        }),
                );
            } else if sel_id == "autoCorrect" {
                let (is_active, lang, agg) = {
                    let h = phoenix_darkcord::host().read();
                    let c = h.config();
                    (
                        c.get_bool("autoCorrect", "isActive", false),
                        c.get_str("autoCorrect", "language", "en"),
                        c.get_str("autoCorrect", "aggressiveness", "low"),
                    )
                };
                panel = panel.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_1()
                        .child(
                            compact_btn("dc-cfg-ac-active", format!("isActive: {}", if is_active { "ON" } else { "OFF" }), if is_active { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("autoCorrect", "isActive", false);
                                    h.config_mut().set_value("autoCorrect", "isActive", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-ac-lang", format!("language: {lang}"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_str("autoCorrect", "language", "en");
                                    let next = match cur.as_str() { "en" => "fr", "fr" => "es", "es" => "de", "de" => "it", "it" => "pt", _ => "en" };
                                    h.config_mut().set_value("autoCorrect", "language", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-ac-agg", format!("aggressiveness: {agg}"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_str("autoCorrect", "aggressiveness", "low");
                                    let next = match cur.as_str() { "low" => "medium", "medium" => "high", _ => "low" };
                                    h.config_mut().set_value("autoCorrect", "aggressiveness", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        ),
                );
            } else if sel_id == "abreviation" {
                let (mode, case_s) = {
                    let h = phoenix_darkcord::host().read();
                    let c = h.config();
                    (
                        c.get_str("abreviation", "matchMode", "word"),
                        c.get_bool("abreviation", "caseSensitive", false),
                    )
                };
                panel = panel.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_1()
                        .child(
                            compact_btn("dc-cfg-ab-mode", format!("matchMode: {mode}"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_str("abreviation", "matchMode", "word");
                                    let next = if cur == "word" { "exact" } else { "word" };
                                    h.config_mut().set_value("abreviation", "matchMode", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-ab-case", format!("caseSensitive: {}", if case_s { "ON" } else { "OFF" }), if case_s { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("abreviation", "caseSensitive", false);
                                    h.config_mut().set_value("abreviation", "caseSensitive", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child({
                            let count = phoenix_darkcord::host()
                                .read()
                                .config()
                                .settings
                                .get("abreviation")
                                .and_then(|m| m.get("map"))
                                .and_then(|v| v.as_object())
                                .map(|m| m.len())
                                .unwrap_or(0);
                            div().flex().flex_row().items_center().gap_2()
                                .child(div().text_xs().text_color(text_muted).child(format!("Active rules (abbreviations): {count}")))
                                .child(
                                    compact_btn("dc-cfg-ab-clr", "Clear Abbreviations", BtnKind::CriticalSecondary)
                                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                            let mut h = phoenix_darkcord::host().write();
                                            h.config_mut().set_value("abreviation", "map", serde_json::json!({}));
                                            let _ = h.save_config();
                                            cx.notify();
                                        })),
                                )
                        }),
                );
            } else if sel_id == "viewIcons" {
                let (fmt, sz) = {
                    let h = phoenix_darkcord::host().read();
                    let c = h.config();
                    (
                        c.get_str("viewIcons", "format", "webp"),
                        c.get_str("viewIcons", "imgSize", "1024"),
                    )
                };
                panel = panel.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_1()
                        .child(
                            compact_btn("dc-cfg-vi-fmt", format!("format: {fmt}"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_str("viewIcons", "format", "webp");
                                    let next = match cur.as_str() { "webp" => "png", "png" => "jpg", _ => "webp" };
                                    h.config_mut().set_value("viewIcons", "format", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-vi-size", format!("imgSize: {sz}"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_str("viewIcons", "imgSize", "1024");
                                    let next = match cur.as_str() {
                                        "128" => "256",
                                        "256" => "512",
                                        "512" => "1024",
                                        "1024" => "2048",
                                        "2048" => "4096",
                                        _ => "128",
                                    };
                                    h.config_mut().set_value("viewIcons", "imgSize", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        ),
                );
            } else if sel_id == "autoStealAvatar" {
                let (save_on, track_srv, notify_on, folder, tracked_n) = {
                    let h = phoenix_darkcord::host().read();
                    let c = h.config();
                    (
                        c.get_bool("autoStealAvatar", "saveOnEnable", true),
                        c.get_bool("autoStealAvatar", "trackServerAvatars", true),
                        c.get_bool("autoStealAvatar", "notifyOnSave", true),
                        c.get_str("autoStealAvatar", "customFolder", ""),
                        c.get_string_list("autoStealAvatar", "trackedUsers").len(),
                    )
                };
                let folder_lbl = if folder.is_empty() { "DarkcordAvatarCache (default)".to_string() } else { folder };
                panel = panel.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().text_xs().text_color(text_muted).child(format!("customFolder: {folder_lbl} | Tracked users: {tracked_n}")))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .gap_1()
                                .child(
                                    compact_btn("dc-cfg-asa-soe", format!("saveOnEnable: {}", if save_on { "ON" } else { "OFF" }), if save_on { BtnKind::Primary } else { BtnKind::Secondary })
                                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                            let mut h = phoenix_darkcord::host().write();
                                            let next = !h.config().get_bool("autoStealAvatar", "saveOnEnable", true);
                                            h.config_mut().set_value("autoStealAvatar", "saveOnEnable", serde_json::json!(next));
                                            let _ = h.save_config();
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    compact_btn("dc-cfg-asa-srv", format!("trackServerAvatars: {}", if track_srv { "ON" } else { "OFF" }), if track_srv { BtnKind::Primary } else { BtnKind::Secondary })
                                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                            let mut h = phoenix_darkcord::host().write();
                                            let next = !h.config().get_bool("autoStealAvatar", "trackServerAvatars", true);
                                            h.config_mut().set_value("autoStealAvatar", "trackServerAvatars", serde_json::json!(next));
                                            let _ = h.save_config();
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    compact_btn("dc-cfg-asa-ntf", format!("notifyOnSave: {}", if notify_on { "ON" } else { "OFF" }), if notify_on { BtnKind::Primary } else { BtnKind::Secondary })
                                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                            let mut h = phoenix_darkcord::host().write();
                                            let next = !h.config().get_bool("autoStealAvatar", "notifyOnSave", true);
                                            h.config_mut().set_value("autoStealAvatar", "notifyOnSave", serde_json::json!(next));
                                            let _ = h.save_config();
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    compact_btn("dc-cfg-asa-clr", "Clear Tracked Users", BtnKind::CriticalSecondary)
                                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                            let mut h = phoenix_darkcord::host().write();
                                            h.config_mut().set_value("autoStealAvatar", "trackedUsers", serde_json::json!([]));
                                            let _ = h.save_config();
                                            cx.notify();
                                        })),
                                ),
                        ),
                );
            } else if sel_id == "realtimeTimestamps" {
                let (fmt, tip, cmp) = {
                    let h = phoenix_darkcord::host().read();
                    let c = h.config();
                    (
                        c.get_str("realtimeTimestamps", "format", "HH:mm:ss"),
                        c.get_bool("realtimeTimestamps", "showInTooltip", true),
                        c.get_bool("realtimeTimestamps", "showInCompact", true),
                    )
                };
                panel = panel.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_1()
                        .child(
                            compact_btn("dc-cfg-rt-fmt", format!("format: {fmt}"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_str("realtimeTimestamps", "format", "HH:mm:ss");
                                    let next = if cur == "HH:mm:ss" { "h:mm:ss A" } else { "HH:mm:ss" };
                                    h.config_mut().set_value("realtimeTimestamps", "format", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-rt-tip", format!("showInTooltip: {}", if tip { "ON" } else { "OFF" }), if tip { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("realtimeTimestamps", "showInTooltip", true);
                                    h.config_mut().set_value("realtimeTimestamps", "showInTooltip", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-rt-cmp", format!("showInCompact: {}", if cmp { "ON" } else { "OFF" }), if cmp { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("realtimeTimestamps", "showInCompact", true);
                                    h.config_mut().set_value("realtimeTimestamps", "showInCompact", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        ),
                );
            } else if sel_id == "showHiddenThings" {
                let (to, inv, modv) = {
                    let h = phoenix_darkcord::host().read();
                    let c = h.config();
                    (
                        c.get_bool("showHiddenThings", "showTimeouts", true),
                        c.get_bool("showHiddenThings", "showInvitesPaused", true),
                        c.get_bool("showHiddenThings", "showModView", true),
                    )
                };
                panel = panel.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_1()
                        .child(
                            compact_btn("dc-cfg-sht-to", format!("showTimeouts: {}", if to { "ON" } else { "OFF" }), if to { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("showHiddenThings", "showTimeouts", true);
                                    h.config_mut().set_value("showHiddenThings", "showTimeouts", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-sht-inv", format!("showInvitesPaused: {}", if inv { "ON" } else { "OFF" }), if inv { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("showHiddenThings", "showInvitesPaused", true);
                                    h.config_mut().set_value("showHiddenThings", "showInvitesPaused", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-sht-mod", format!("showModView: {}", if modv { "ON" } else { "OFF" }), if modv { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("showHiddenThings", "showModView", true);
                                    h.config_mut().set_value("showHiddenThings", "showModView", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        ),
                );
            } else if sel_id == "callTimer" {
                let mut row = div().flex().flex_row().flex_wrap().gap_1();
                for (k, def) in [
                    ("allCallTimers", true),
                    ("showWithoutHover", true),
                    ("showRoleColor", false),
                    ("showSeconds", true),
                    ("watchLargeGuilds", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("callTimer", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-ct-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Primary } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("callTimer", k, def);
                            h.config_mut().set_value("callTimer", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let fmt = phoenix_darkcord::host().read().config().get_str("callTimer", "format", "stopwatch");
                row = row.child(
                    compact_btn("dc-cfg-ct-fmt", format!("format: {fmt}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("callTimer", "format", "stopwatch");
                            let next = if cur == "stopwatch" { "human" } else { "stopwatch" };
                            h.config_mut().set_value("callTimer", "format", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "unlimitedAccounts" {
                let max_acc = phoenix_darkcord::host().read().config().get_usize("unlimitedAccounts", "maxAccounts", 0);
                let label = if max_acc == 0 { "maxAccounts: 0 (unlimited)".to_string() } else { format!("maxAccounts: {max_acc}") };
                panel = panel.child(
                    compact_btn("dc-cfg-ua-max", label, BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("unlimitedAccounts", "maxAccounts", 0);
                            let next = match cur { 0 => 5, 5 => 10, 10 => 25, 25 => 50, _ => 0 };
                            h.config_mut().set_value("unlimitedAccounts", "maxAccounts", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
            } else if sel_id == "fakeAccount" {
                let count = phoenix_darkcord::plugins::hooks::FakeAccountPlugin::switcher_users(
                    phoenix_darkcord::host().read().config(),
                ).len();
                panel = panel.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(div().text_xs().text_color(text_muted).child(format!("Switcher accounts saved: {count} (right-click user -> Add to Switcher)")))
                        .child(
                            compact_btn("dc-cfg-fa-clr", "Clear Switcher", BtnKind::CriticalSecondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    phoenix_darkcord::plugins::hooks::FakeAccountPlugin::clear_switcher(h.config_mut());
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        ),
                );
            } else if sel_id == "mutualScanner" {
                panel = panel.child(
                    compact_btn("dc-cfg-ms-open", "Open Scan Results Folder", BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let dir = phoenix_darkcord::darkcord_data_dir().join("mutual-scans");
                            phoenix_darkcord::open_folder_in_os(&dir);
                            phoenix_darkcord::log::plugin("mutualScanner", format!("opened {:?}", dir));
                            cx.notify();
                        })),
                );
            } else if sel_id == "lockGroup" {
                let mut row = div().flex().flex_row().flex_wrap().gap_1();
                for (k, def) in [
                    ("showNotifications", true),
                    ("showLeaveAllGroups", true),
                    ("debugMode", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("lockGroup", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-lg-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Primary } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("lockGroup", k, def);
                            h.config_mut().set_value("lockGroup", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "streamProof" {
                let auto_en = phoenix_darkcord::host().read().config().get_bool("streamProof", "autoEnableWithStream", false);
                let sp_active = phoenix_darkcord::plugins::wave2_batch3::StreamProofPlugin::is_active();
                panel = panel.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_1()
                        .child(
                            compact_btn(
                                "dc-cfg-sp-toggle",
                                format!("StreamProof: {}", if sp_active { "ON" } else { "OFF" }),
                                if sp_active { BtnKind::Primary } else { BtnKind::Secondary },
                            )
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let next = phoenix_darkcord::plugins::wave2_batch3::StreamProofPlugin::toggle();
                                phoenix_darkcord::log::plugin("streamProof", if next { "StreamProof enabled" } else { "StreamProof disabled" });
                                cx.notify();
                            })),
                        )
                        .child(
                            compact_btn(
                                "dc-cfg-sp-auto",
                                format!("autoEnableWithStream: {}", if auto_en { "ON" } else { "OFF" }),
                                if auto_en { BtnKind::Primary } else { BtnKind::Secondary },
                            )
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let next = !h.config().get_bool("streamProof", "autoEnableWithStream", false);
                                h.config_mut().set_value("streamProof", "autoEnableWithStream", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                        ),
                );
            } else if sel_id == "crashHandler" {
                let mut row = div().flex().flex_row().flex_wrap().gap_1();
                for (k, def) in [
                    ("attemptToPreventCrashes", true),
                    ("attemptToNavigateToHome", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("crashHandler", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-ch-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Primary } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("crashHandler", k, def);
                            h.config_mut().set_value("crashHandler", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let st = phoenix_darkcord::plugins::hooks::CrashHandlerPlugin::state();
                row = row.child(
                    compact_btn(
                        "dc-cfg-ch-reset",
                        format!("Reset guard ({} recovered)", st.recovery_count),
                        BtnKind::Secondary,
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        phoenix_darkcord::plugins::hooks::CrashHandlerPlugin::reset_guard();
                        phoenix_darkcord::log::plugin("crashHandler", "Crash guard reset");
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "ClientDiagnostics" {
                let mut row = div().flex().flex_row().flex_wrap().gap_1();
                let sort_by = phoenix_darkcord::host().read().config().get_str("ClientDiagnostics", "sortBy", "impact");
                row = row.child(
                    compact_btn("dc-cfg-cd-sort", format!("sortBy: {sort_by}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("ClientDiagnostics", "sortBy", "impact");
                            let next = match cur.as_str() {
                                "impact" => "cpu",
                                "cpu" => "memory",
                                "memory" => "calls",
                                "calls" => "resources",
                                _ => "impact",
                            };
                            h.config_mut().set_value("ClientDiagnostics", "sortBy", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let ref_ms = phoenix_darkcord::host().read().config().get_usize("ClientDiagnostics", "refreshMs", 1000);
                row = row.child(
                    compact_btn("dc-cfg-cd-ref", format!("refreshMs: {ref_ms}ms"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("ClientDiagnostics", "refreshMs", 1000);
                            let next = match cur { 250 => 500, 500 => 1000, 1000 => 2000, 2000 => 5000, _ => 250 };
                            h.config_mut().set_value("ClientDiagnostics", "refreshMs", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let slow_ms = phoenix_darkcord::host().read().config().get_usize("ClientDiagnostics", "slowCallThresholdMs", 16);
                row = row.child(
                    compact_btn("dc-cfg-cd-slow", format!("slowCallThresholdMs: {slow_ms}ms"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("ClientDiagnostics", "slowCallThresholdMs", 16);
                            let next = match cur { 8 => 16, 16 => 33, 33 => 50, 50 => 100, _ => 8 };
                            h.config_mut().set_value("ClientDiagnostics", "slowCallThresholdMs", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                for (k, def) in [
                    ("showDisabled", false),
                    ("showApiPlugins", false),
                    ("trackMemory", true),
                    ("lagNotifications", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("ClientDiagnostics", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-cd-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Primary } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("ClientDiagnostics", k, def);
                            h.config_mut().set_value("ClientDiagnostics", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let total_calls = phoenix_darkcord::plugins::hooks::ClientDiagnosticsPlugin::total_calls();
                row = row.child(
                    compact_btn(
                        "dc-cfg-cd-reset",
                        format!("Reset stats ({total_calls} calls)"),
                        BtnKind::Secondary,
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        phoenix_darkcord::plugins::hooks::ClientDiagnosticsPlugin::reset();
                        phoenix_darkcord::log::plugin("ClientDiagnostics", "Diagnostics stats reset");
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "spotifyCrack" {
                let mut row = div().flex().flex_row().flex_wrap().gap_1();
                for (k, def) in [
                    ("noSpotifyAutoPause", true),
                    ("keepSpotifyActivityOnIdle", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("spotifyCrack", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-spc-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Primary } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("spotifyCrack", k, def);
                            h.config_mut().set_value("spotifyCrack", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "translate" {
                let mut row = div().flex().flex_row().flex_wrap().gap_1();
                let svc = phoenix_darkcord::host().read().config().get_str("translate", "service", "google");
                row = row.child(
                    compact_btn("dc-cfg-tr-svc", format!("service: {svc}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("translate", "service", "google");
                            let next = match cur.as_str() { "google" => "deepl", "deepl" => "deepl-pro", _ => "google" };
                            h.config_mut().set_value("translate", "service", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                for (k, def) in [
                    ("autoTranslate", false),
                    ("autoTranslateReceived", false),
                    ("showAutoTranslateTooltip", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("translate", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-tr-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Primary } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("translate", k, def);
                            h.config_mut().set_value("translate", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let (ri, ro, si, so, key_set) = {
                    let h = phoenix_darkcord::host().read();
                    let c = h.config();
                    (
                        c.get_str("translate", "receivedInput", "auto"),
                        c.get_str("translate", "receivedOutput", "fr"),
                        c.get_str("translate", "sentInput", "auto"),
                        c.get_str("translate", "sentOutput", "en"),
                        !c.get_str("translate", "deeplApiKey", "").is_empty(),
                    )
                };
                row = row.child(div().text_xs().text_color(text_muted).child(format!(
                    "receivedInput: {ri} | receivedOutput: {ro} | sentInput: {si} | sentOutput: {so} | deeplApiKey: {}",
                    if key_set { "set" } else { "empty" }
                )));
                panel = panel.child(row);
            } else if sel_id == "channelWallpaper" {
                let (sync_f, blur_px, opacity, def_wp, wp_count, vps_url, vps_pw) = {
                    let h = phoenix_darkcord::host().read();
                    let c = h.config();
                    (
                        c.get_bool("channelWallpaper", "syncWithFriends", true),
                        c.get_usize("channelWallpaper", "blur", 0),
                        c.get_value("channelWallpaper", "opacity").and_then(|v| v.as_f64()).unwrap_or(0.3),
                        c.get_str("channelWallpaper", "defaultWallpaper", ""),
                        c.get_value("channelWallpaper", "wallpapers").and_then(|v| v.as_object()).map(|m| m.len()).unwrap_or(0),
                        c.get_str("channelWallpaper", "vpsUrl", ""),
                        c.get_str("channelWallpaper", "vpsPassword", "darkcord"),
                    )
                };
                panel = panel.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .gap_1()
                                .child(
                                    compact_btn("dc-cfg-cw-sync", format!("syncWithFriends: {}", if sync_f { "ON" } else { "OFF" }), if sync_f { BtnKind::Primary } else { BtnKind::Secondary })
                                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                            let mut h = phoenix_darkcord::host().write();
                                            let next = !h.config().get_bool("channelWallpaper", "syncWithFriends", true);
                                            h.config_mut().set_value("channelWallpaper", "syncWithFriends", serde_json::json!(next));
                                            let _ = h.save_config();
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    compact_btn("dc-cfg-cw-blur", format!("blur: {blur_px}px"), BtnKind::Secondary)
                                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                            let mut h = phoenix_darkcord::host().write();
                                            let cur = h.config().get_usize("channelWallpaper", "blur", 0);
                                            let next = match cur { 0 => 4, 4 => 8, 8 => 16, _ => 0 };
                                            h.config_mut().set_value("channelWallpaper", "blur", serde_json::json!(next));
                                            let _ = h.save_config();
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    compact_btn("dc-cfg-cw-op", format!("opacity: {opacity:.1}"), BtnKind::Secondary)
                                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                            let mut h = phoenix_darkcord::host().write();
                                            let cur = h.config().get_value("channelWallpaper", "opacity").and_then(|v| v.as_f64()).unwrap_or(0.3);
                                            let next = if cur < 0.25 { 0.3 } else if cur < 0.45 { 0.5 } else if cur < 0.75 { 0.8 } else if cur < 0.95 { 1.0 } else { 0.1 };
                                            h.config_mut().set_value("channelWallpaper", "opacity", serde_json::json!(next));
                                            let _ = h.save_config();
                                            cx.notify();
                                        })),
                                ),
                        )
                        .child(div().text_xs().text_color(text_muted).child(format!(
                            "wallpapers: {wp_count} | defaultWallpaper: {} | vpsUrl: {} | vpsPassword: {}",
                            if def_wp.is_empty() { "none" } else { "set" },
                            if vps_url.is_empty() { "hidden-msgs" } else { &vps_url },
                            if vps_pw.is_empty() { "empty" } else { "set" },
                        ))),
                );
            } else if sel_id == "lastSeen" {
                let lang = phoenix_darkcord::host().read().config().get_str("lastSeen", "language", "en");
                panel = panel.child(
                    compact_btn("dc-cfg-ls-lang", format!("language: {lang}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("lastSeen", "language", "en");
                            let next = if cur == "en" { "fr" } else { "en" };
                            h.config_mut().set_value("lastSeen", "language", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
            } else if sel_id == "DynamicIslande" {
                let mut row = div().flex().flex_row().flex_wrap().gap_1();
                let ic = phoenix_darkcord::host().read().config().get_str("DynamicIslande", "islandColor", "blur");
                row = row.child(
                    compact_btn("dc-cfg-di-col", format!("islandColor: {ic}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("DynamicIslande", "islandColor", "blur");
                            let next = match cur.as_str() {
                                "blur" => "transparent",
                                "transparent" => "theme",
                                "theme" => "amoled",
                                "amoled" => "white",
                                "white" => "blue",
                                "blue" => "pink",
                                _ => "blur",
                            };
                            h.config_mut().set_value("DynamicIslande", "islandColor", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                for (k, def) in [
                    ("keepIslandVisible", false),
                    ("showSpotifyIsland", true),
                    ("showSoundCordIsland", true),
                    ("showVoiceIsland", true),
                    ("showScreenShareIsland", true),
                    ("morphNotifications", true),
                    ("showSpotifyPanel", false),
                    ("showCallControls", true),
                    ("showCallParticipants", true),
                    ("showParticipantButtons", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("DynamicIslande", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-di-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Primary } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("DynamicIslande", k, def);
                            h.config_mut().set_value("DynamicIslande", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "SaveProfile" {
                panel = panel.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(div().text_xs().text_color(text_muted).child("Presets Manager (presetsManager)"))
                        .child(
                            compact_btn("dc-cfg-sp-open", "Open Saved Profiles Folder", BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let dir = phoenix_darkcord::darkcord_data_dir().join("saved-profiles");
                                    phoenix_darkcord::open_folder_in_os(&dir);
                                    phoenix_darkcord::log::plugin("SaveProfile", format!("opened {:?}", dir));
                                    cx.notify();
                                })),
                        ),
                );
            } else if sel_id == "SaveThem" {
                panel = panel.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(div().text_xs().text_color(text_muted).child("Presets Manager (presetsManager)"))
                        .child(
                            compact_btn("dc-cfg-st-open", "Open Saved Them Folder", BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let dir = phoenix_darkcord::darkcord_data_dir().join("saved-them");
                                    phoenix_darkcord::open_folder_in_os(&dir);
                                    phoenix_darkcord::log::plugin("SaveThem", format!("opened {:?}", dir));
                                    cx.notify();
                                })),
                        ),
                );
            } else if sel_id == "SecureBookmarks" {
                let (use_pw, pw_set) = {
                    let h = phoenix_darkcord::host().read();
                    let c = h.config();
                    (
                        c.get_bool("SecureBookmarks", "usePassword", true),
                        !c.get_str("SecureBookmarks", "password", "").is_empty(),
                    )
                };
                panel = panel.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            compact_btn("dc-cfg-sb-usepw", format!("usePassword: {}", if use_pw { "ON" } else { "OFF" }), if use_pw { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("SecureBookmarks", "usePassword", true);
                                    h.config_mut().set_value("SecureBookmarks", "usePassword", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(div().text_xs().text_color(text_muted).child(format!("password: {}", if pw_set { "set" } else { "empty" }))),
                );
            } else if sel_id == "SmoothType" {
                let (delay, anim, caret) = {
                    let h = phoenix_darkcord::host().read();
                    let c = h.config();
                    (
                        c.get_usize("SmoothType", "transitionDelay", 60),
                        c.get_str("SmoothType", "animationType", "ease"),
                        c.get_str("SmoothType", "caretColor", "#ffffff"),
                    )
                };
                panel = panel.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_1()
                        .child(
                            compact_btn("dc-cfg-st-delay", format!("transitionDelay: {delay}ms"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_usize("SmoothType", "transitionDelay", 60);
                                    let next = match cur { 20 => 40, 40 => 60, 60 => 100, 100 => 150, _ => 20 };
                                    h.config_mut().set_value("SmoothType", "transitionDelay", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-st-anim", format!("animationType: {anim}"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_str("SmoothType", "animationType", "ease");
                                    let next = match cur.as_str() {
                                        "ease" => "linear",
                                        "linear" => "ease-in",
                                        "ease-in" => "ease-out",
                                        "ease-out" => "ease-in-out",
                                        _ => "ease",
                                    };
                                    h.config_mut().set_value("SmoothType", "animationType", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-st-caret", format!("caretColor: {caret}"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_str("SmoothType", "caretColor", "#ffffff");
                                    let next = match cur.as_str() {
                                        "#ffffff" => "#7c3aed",
                                        "#7c3aed" => "#43b581",
                                        "#43b581" => "#faa61a",
                                        _ => "#ffffff",
                                    };
                                    h.config_mut().set_value("SmoothType", "caretColor", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        ),
                );
            } else if sel_id == "antiDeleteMessage" {
                let (en, dm, max_c, bl) = {
                    let h = phoenix_darkcord::host().read();
                    let c = h.config();
                    (
                        c.get_bool("antiDeleteMessage", "enabled", true),
                        c.get_bool("antiDeleteMessage", "dmProtection", false),
                        c.get_usize("antiDeleteMessage", "maxCacheSize", 500),
                        c.get_str("antiDeleteMessage", "serverBlacklist", ""),
                    )
                };
                panel = panel.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_1()
                        .child(
                            compact_btn("dc-cfg-adm-en", format!("enabled: {}", if en { "ON" } else { "OFF" }), if en { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("antiDeleteMessage", "enabled", true);
                                    h.config_mut().set_value("antiDeleteMessage", "enabled", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-adm-dm", format!("dmProtection: {}", if dm { "ON" } else { "OFF" }), if dm { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("antiDeleteMessage", "dmProtection", false);
                                    h.config_mut().set_value("antiDeleteMessage", "dmProtection", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-adm-max", format!("maxCacheSize: {max_c}"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_usize("antiDeleteMessage", "maxCacheSize", 500);
                                    let next = match cur { 250 => 500, 500 => 1000, 1000 => 2000, _ => 250 };
                                    h.config_mut().set_value("antiDeleteMessage", "maxCacheSize", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(div().text_xs().text_color(text_muted).child(format!("serverBlacklist: {}", if bl.is_empty() { "empty" } else { "set" }))),
                );
            } else if sel_id == "antiNickname" {
                let st = phoenix_darkcord::host().read().config().get_bool("antiNickname", "showToast", true);
                panel = panel.child(
                    compact_btn("dc-cfg-an-toast", format!("showToast: {}", if st { "ON" } else { "OFF" }), if st { BtnKind::Primary } else { BtnKind::Secondary })
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("antiNickname", "showToast", true);
                            h.config_mut().set_value("antiNickname", "showToast", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
            } else if sel_id == "audioLimiter" {
                let (en, max_v, atk) = {
                    let h = phoenix_darkcord::host().read();
                    let c = h.config();
                    (
                        c.get_bool("audioLimiter", "enabled", false),
                        c.get_value("audioLimiter", "maxVolume").and_then(|v| v.as_i64()).unwrap_or(-6),
                        c.get_usize("audioLimiter", "attack", 2),
                    )
                };
                panel = panel.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_1()
                        .child(
                            compact_btn("dc-cfg-al-en", format!("enabled: {}", if en { "ON" } else { "OFF" }), if en { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("audioLimiter", "enabled", false);
                                    h.config_mut().set_value("audioLimiter", "enabled", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-al-mv", format!("maxVolume: {max_v} dB"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_value("audioLimiter", "maxVolume").and_then(|v| v.as_i64()).unwrap_or(-6);
                                    let next = match cur { -12 => -9, -9 => -6, -6 => -3, -3 => 0, _ => -12 };
                                    h.config_mut().set_value("audioLimiter", "maxVolume", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-al-atk", format!("attack: {atk}ms"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_usize("audioLimiter", "attack", 2);
                                    let next = match cur { 1 => 2, 2 => 5, 5 => 10, _ => 1 };
                                    h.config_mut().set_value("audioLimiter", "attack", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        ),
                );
            } else if sel_id == "autoAFK" {
                let (mins, mouse, status) = {
                    let h = phoenix_darkcord::host().read();
                    let c = h.config();
                    (
                        c.get_usize("autoAFK", "afkAfterMinutes", 15),
                        c.get_bool("autoAFK", "mouseMovementCountsAsActivity", true),
                        c.get_str("autoAFK", "activeStatus", "online"),
                    )
                };
                panel = panel.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_1()
                        .child(
                            compact_btn("dc-cfg-afk-min", format!("afkAfterMinutes: {mins}m"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_usize("autoAFK", "afkAfterMinutes", 15);
                                    let next = match cur { 5 => 10, 10 => 15, 15 => 30, 30 => 60, _ => 5 };
                                    h.config_mut().set_value("autoAFK", "afkAfterMinutes", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-afk-m", format!("mouseMovementCountsAsActivity: {}", if mouse { "ON" } else { "OFF" }), if mouse { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("autoAFK", "mouseMovementCountsAsActivity", true);
                                    h.config_mut().set_value("autoAFK", "mouseMovementCountsAsActivity", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-afk-st", format!("activeStatus: {status}"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_str("autoAFK", "activeStatus", "online");
                                    let next = match cur.as_str() { "online" => "idle", "idle" => "dnd", _ => "online" };
                                    h.config_mut().set_value("autoAFK", "activeStatus", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        ),
                );
            } else if sel_id == "autoClaim" {
                let (en, btn_idx, safe, cd, cat_set, bot_set) = {
                    let h = phoenix_darkcord::host().read();
                    let c = h.config();
                    (
                        c.get_bool("autoClaim", "enableClaimTicket", false),
                        c.get_usize("autoClaim", "claimButtonIndex", 0),
                        c.get_bool("autoClaim", "safeMode", false),
                        c.get_usize("autoClaim", "claimCooldown", 0),
                        !c.get_str("autoClaim", "claimCategoryId", "").is_empty(),
                        !c.get_str("autoClaim", "claimBotId", "").is_empty(),
                    )
                };
                panel = panel.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_1()
                        .child(
                            compact_btn("dc-cfg-aclm-en", format!("enableClaimTicket: {}", if en { "ON" } else { "OFF" }), if en { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("autoClaim", "enableClaimTicket", false);
                                    h.config_mut().set_value("autoClaim", "enableClaimTicket", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-aclm-idx", format!("claimButtonIndex: {}", btn_idx + 1), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_usize("autoClaim", "claimButtonIndex", 0);
                                    let next = (cur + 1) % 5;
                                    h.config_mut().set_value("autoClaim", "claimButtonIndex", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-aclm-safe", format!("safeMode: {}", if safe { "ON" } else { "OFF" }), if safe { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("autoClaim", "safeMode", false);
                                    h.config_mut().set_value("autoClaim", "safeMode", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-aclm-cd", format!("claimCooldown: {cd}s"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_usize("autoClaim", "claimCooldown", 0);
                                    let next = match cur { 0 => 5, 5 => 10, 10 => 30, _ => 0 };
                                    h.config_mut().set_value("autoClaim", "claimCooldown", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(div().text_xs().text_color(text_muted).child(format!(
                            "claimCategoryId: {} | claimBotId: {}",
                            if cat_set { "set" } else { "empty" },
                            if bot_set { "set" } else { "empty" },
                        ))),
                );
            } else if sel_id == "autoModBypass" {
                let ts = phoenix_darkcord::host().read().config().get_str("autoModBypass", "textStyle", "undetected");
                panel = panel.child(
                    compact_btn("dc-cfg-amb-style", format!("textStyle: {ts}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("autoModBypass", "textStyle", "undetected");
                            let next = match cur.as_str() {
                                "undetected" => "fraktur",
                                "fraktur" => "zalgo",
                                "zalgo" => "squared",
                                "squared" => "circled",
                                "circled" => "boldItalic",
                                "boldItalic" => "fullWidth",
                                "fullWidth" => "strikethrough",
                                "strikethrough" => "invisibleSeparator",
                                "invisibleSeparator" => "custom1",
                                "custom1" => "custom2",
                                "custom2" => "custom3",
                                _ => "undetected",
                            };
                            h.config_mut().set_value("autoModBypass", "textStyle", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
            } else if sel_id == "customStream" {
                let mut row = div().flex().flex_row().flex_wrap().gap_1();
                for (k, def) in [
                    ("replaceEnabled", true),
                    ("slideshowEnabled", false),
                    ("slideshowRandom", false),
                    ("showInfoBadges", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("customStream", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-cs-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Primary } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("customStream", k, def);
                            h.config_mut().set_value("customStream", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "darkcordAI" {
                let (prov, temp, api_set, model_s, sys_set, o_url, o_mod) = {
                    let h = phoenix_darkcord::host().read();
                    let c = h.config();
                    (
                        c.get_str("darkcordAI", "provider", "auto"),
                        c.get_value("darkcordAI", "temperature").and_then(|v| v.as_f64()).unwrap_or(0.7),
                        !c.get_str("darkcordAI", "apiKey", "").is_empty(),
                        c.get_str("darkcordAI", "model", ""),
                        !c.get_str("darkcordAI", "systemPrompt", "").is_empty(),
                        c.get_str("darkcordAI", "ollamaUrl", "http://127.0.0.1:11434"),
                        c.get_str("darkcordAI", "ollamaModel", ""),
                    )
                };
                panel = panel.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .gap_1()
                                .child(
                                    compact_btn("dc-cfg-ai-prov", format!("provider: {prov}"), BtnKind::Secondary)
                                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                            let mut h = phoenix_darkcord::host().write();
                                            let cur = h.config().get_str("darkcordAI", "provider", "auto");
                                            let next = match cur.as_str() { "auto" => "ollama", "ollama" => "groq", _ => "auto" };
                                            h.config_mut().set_value("darkcordAI", "provider", serde_json::json!(next));
                                            let _ = h.save_config();
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    compact_btn("dc-cfg-ai-temp", format!("temperature: {temp:.1}"), BtnKind::Secondary)
                                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                            let mut h = phoenix_darkcord::host().write();
                                            let cur = h.config().get_value("darkcordAI", "temperature").and_then(|v| v.as_f64()).unwrap_or(0.7);
                                            let next = if cur < 0.25 { 0.3 } else if cur < 0.55 { 0.7 } else if cur < 0.85 { 1.0 } else { 0.0 };
                                            h.config_mut().set_value("darkcordAI", "temperature", serde_json::json!(next));
                                            let _ = h.save_config();
                                            cx.notify();
                                        })),
                                ),
                        )
                        .child(div().text_xs().text_color(text_muted).child(format!(
                            "apiKey: {} | model: {} | systemPrompt: {} | ollamaUrl: {o_url} | ollamaModel: {}",
                            if api_set { "set" } else { "empty" },
                            if model_s.is_empty() { "default" } else { &model_s },
                            if sys_set { "custom" } else { "default" },
                            if o_mod.is_empty() { "auto" } else { &o_mod },
                        ))),
                );
            } else if sel_id == "equicordHelper" {
                let mut row = div().flex().flex_row().flex_wrap().gap_1();
                for k in [
                    "noMirroredCamera",
                    "removeActivitySection",
                    "showYourOwnActivityButtons",
                    "refreshSlashCommands",
                    "forceRoleIcon",
                    "accountStandingButton",
                    "restoreFileDownloadButton",
                    "noBulletPoints",
                    "noModalAnimation",
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("equicordHelper", k, false);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-eh-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Primary } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("equicordHelper", k, false);
                            h.config_mut().set_value("equicordHelper", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "equicordToolbox" {
                let sp = phoenix_darkcord::host().read().config().get_bool("equicordToolbox", "showPluginMenu", true);
                panel = panel.child(
                    compact_btn("dc-cfg-et-menu", format!("showPluginMenu: {}", if sp { "ON" } else { "OFF" }), if sp { BtnKind::Primary } else { BtnKind::Secondary })
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("equicordToolbox", "showPluginMenu", true);
                            h.config_mut().set_value("equicordToolbox", "showPluginMenu", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
            } else if sel_id == "fastDiscord" {
                let mut row = div().flex().flex_row().flex_wrap().gap_1();
                for (k, def) in [
                    ("disableSpringAnimations", true),
                    ("disableTypingDots", true),
                    ("noGifAvatars", true),
                    ("noAnimatedEmoji", false),
                    ("noStickers", false),
                    ("noActivities", false),
                    ("noVideoAutoplay", false),
                    ("noSoundboardPreview", true),
                    ("reduceBlurEffects", true),
                    ("disableHoverTransitions", false),
                    ("limitMsgCache", true),
                    ("reduceFpsBackground", true),
                    ("throttlePresence", false),
                    ("lowEndMode", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("fastDiscord", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-fd-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Primary } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("fastDiscord", k, def);
                            h.config_mut().set_value("fastDiscord", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "fastPing" {
                let ts = phoenix_darkcord::host().read().config().get_bool("fastPing", "trailingSpace", true);
                panel = panel.child(
                    compact_btn("dc-cfg-fp-ts", format!("trailingSpace: {}", if ts { "ON" } else { "OFF" }), if ts { BtnKind::Primary } else { BtnKind::Secondary })
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("fastPing", "trailingSpace", true);
                            h.config_mut().set_value("fastPing", "trailingSpace", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
            } else if sel_id == "autoDM" {
                let (delay, shuffle) = {
                    let h = phoenix_darkcord::host().read();
                    let c = h.config();
                    (
                        c.get_usize("autoDM", "defaultDelay", 5000),
                        c.get_bool("autoDM", "defaultShuffle", true),
                    )
                };
                panel = panel.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_1()
                        .child(
                            compact_btn("dc-cfg-flp-del", format!("Delay: {}s (2s–30s)", delay / 1000), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_usize("autoDM", "defaultDelay", 5000);
                                    let next = match cur { 2000 => 3000, 3000 => 5000, 5000 => 8000, 8000 => 10000, 10000 => 15000, 15000 => 20000, 20000 => 30000, _ => 2000 };
                                    h.config_mut().set_value("autoDM", "defaultDelay", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-flp-shf", format!("defaultShuffle: {}", if shuffle { "ON" } else { "OFF" }), if shuffle { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("autoDM", "defaultShuffle", true);
                                    h.config_mut().set_value("autoDM", "defaultShuffle", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        ),
                );
            } else if sel_id == "friendDM" {
                let (delay_ms, excluded_count) = {
                    let h = phoenix_darkcord::host().read();
                    let c = h.config();
                    (
                        c.get_usize("friendDM", "defaultDelay", 5000),
                        c.get_string_list("friendDM", "excludedFriends").len(),
                    )
                };
                panel = panel.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .items_center()
                        .child(
                            div()
                                .px_2()
                                .py_1()
                                .rounded_md()
                                .bg(rgb(0x1f1930))
                                .border_1()
                                .border_color(rgb(0x4a3869))
                                .text_xs()
                                .text_color(rgb(0xd8b4fe))
                                .child(format!("Scope: Friends Only · Excluded: {excluded_count}")),
                        )
                        .child(
                            div()
                                .id("dc-frienddm-delay")
                                .px_3()
                                .py_1()
                                .rounded_md()
                                .bg(rgb(0x2a2438))
                                .border_1()
                                .border_color(rgb(0x7c3aed))
                                .text_xs()
                                .text_color(rgb(0xf5f2ff))
                                .cursor_pointer()
                                .on_click(cx.listener(|_a, _, _, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_usize("friendDM", "defaultDelay", 5000);
                                    let next = match cur {
                                        2000 => 3000,
                                        3000 => 5000,
                                        5000 => 8000,
                                        8000 => 10000,
                                        10000 => 15000,
                                        15000 => 20000,
                                        20000 => 30000,
                                        _ => 2000,
                                    };
                                    h.config_mut().set_value("friendDM", "defaultDelay", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                }))
                                .child(format!("Delay: {}s (click: 2s–30s)", delay_ms / 1000)),
                        ),
                );
            } else if sel_id == "ignoreCalls" {
                let raw = phoenix_darkcord::host().read().config().get_str("ignoreCalls", "permanentlyIgnoredUsers", "");
                let count = raw.split(',').filter(|s| !s.trim().is_empty()).count();
                panel = panel.child(
                    div().text_xs().text_color(text_muted).child(format!("permanentlyIgnoredUsers: {count} user ID(s)")),
                );
            } else if sel_id == "imageZoom" {
                let mut row = div().flex().flex_row().flex_wrap().gap_1();
                for (k, def) in [
                    ("saveZoomValues", true),
                    ("invertScroll", true),
                    ("nearestNeighbour", false),
                    ("square", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("imageZoom", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-iz-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Primary } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("imageZoom", k, def);
                            h.config_mut().set_value("imageZoom", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let zoom = phoenix_darkcord::host().read().config().get_usize("imageZoom", "zoom", 2);
                let size = phoenix_darkcord::host().read().config().get_usize("imageZoom", "size", 100);
                let speed = phoenix_darkcord::host().read().config().get_value("imageZoom", "zoomSpeed").and_then(|v| v.as_f64()).unwrap_or(0.5);
                row = row
                    .child(
                        compact_btn("dc-cfg-iz-zoom", format!("zoom: {zoom}x"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_usize("imageZoom", "zoom", 2);
                                let next = match cur { 2 => 3, 3 => 4, 4 => 6, _ => 2 };
                                h.config_mut().set_value("imageZoom", "zoom", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn("dc-cfg-iz-size", format!("size: {size}px"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_usize("imageZoom", "size", 100);
                                let next = match cur { 100 => 150, 150 => 200, 200 => 300, _ => 100 };
                                h.config_mut().set_value("imageZoom", "size", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn("dc-cfg-iz-spd", format!("zoomSpeed: {speed:.1}"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_value("imageZoom", "zoomSpeed").and_then(|v| v.as_f64()).unwrap_or(0.5);
                                let next = if cur < 0.35 { 0.5 } else if cur < 0.75 { 1.0 } else if cur < 1.5 { 2.0 } else { 0.2 };
                                h.config_mut().set_value("imageZoom", "zoomSpeed", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    );
                panel = panel.child(row);
            } else if sel_id == "liveWallpaper" {
                let (op, blur, br, muted, vol) = {
                    let h = phoenix_darkcord::host().read();
                    let c = h.config();
                    (
                        c.get_value("liveWallpaper", "opacity").and_then(|v| v.as_f64()).unwrap_or(0.15),
                        c.get_usize("liveWallpaper", "blur", 0),
                        c.get_value("liveWallpaper", "brightness").and_then(|v| v.as_f64()).unwrap_or(1.0),
                        c.get_bool("liveWallpaper", "muted", true),
                        c.get_value("liveWallpaper", "volume").and_then(|v| v.as_f64()).unwrap_or(1.0),
                    )
                };
                panel = panel.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_1()
                        .child(
                            compact_btn("dc-cfg-lw-op", format!("opacity: {op:.2}"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_value("liveWallpaper", "opacity").and_then(|v| v.as_f64()).unwrap_or(0.15);
                                    let next = if cur < 0.2 { 0.25 } else if cur < 0.35 { 0.5 } else { 0.15 };
                                    h.config_mut().set_value("liveWallpaper", "opacity", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-lw-blur", format!("blur: {blur}px"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_usize("liveWallpaper", "blur", 0);
                                    let next = match cur { 0 => 4, 4 => 8, 8 => 16, _ => 0 };
                                    h.config_mut().set_value("liveWallpaper", "blur", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-lw-br", format!("brightness: {br:.1}"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_value("liveWallpaper", "brightness").and_then(|v| v.as_f64()).unwrap_or(1.0);
                                    let next = if cur < 0.7 { 1.0 } else if cur < 1.3 { 1.5 } else { 0.5 };
                                    h.config_mut().set_value("liveWallpaper", "brightness", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-lw-mut", format!("muted: {}", if muted { "ON" } else { "OFF" }), if muted { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("liveWallpaper", "muted", true);
                                    h.config_mut().set_value("liveWallpaper", "muted", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-lw-vol", format!("volume: {vol:.1}"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_value("liveWallpaper", "volume").and_then(|v| v.as_f64()).unwrap_or(1.0);
                                    let next = if cur < 0.4 { 0.5 } else if cur < 0.8 { 1.0 } else { 0.25 };
                                    h.config_mut().set_value("liveWallpaper", "volume", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        ),
                );
            } else if sel_id == "massMention" {
                let (del, ex_bots) = {
                    let h = phoenix_darkcord::host().read();
                    let c = h.config();
                    (
                        c.get_usize("massMention", "delayBetweenMessages", 5000),
                        c.get_bool("massMention", "excludeBots", true),
                    )
                };
                panel = panel.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_1()
                        .child(
                            compact_btn("dc-cfg-mm-del", format!("delayBetweenMessages: {del}ms"), BtnKind::Secondary)
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_usize("massMention", "delayBetweenMessages", 5000);
                                    let next = match cur { 2000 => 5000, 5000 => 10000, _ => 2000 };
                                    h.config_mut().set_value("massMention", "delayBetweenMessages", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        )
                        .child(
                            compact_btn("dc-cfg-mm-bots", format!("excludeBots: {}", if ex_bots { "ON" } else { "OFF" }), if ex_bots { BtnKind::Primary } else { BtnKind::Secondary })
                                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let next = !h.config().get_bool("massMention", "excludeBots", true);
                                    h.config_mut().set_value("massMention", "excludeBots", serde_json::json!(next));
                                    let _ = h.save_config();
                                    cx.notify();
                                })),
                        ),
                );
            } else if sel_id == "memberCount" {
                let mut row = div().flex().flex_row().flex_wrap().gap_1();
                for (k, def) in [("toolTip", true), ("memberList", true), ("voiceActivity", false)] {
                    let on = phoenix_darkcord::host().read().config().get_bool("memberCount", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-mcnt-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Primary } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("memberCount", k, def);
                            h.config_mut().set_value("memberCount", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "messageLogger" {
                let mut row = div().flex().flex_row().flex_wrap().gap_1();
                let ds = phoenix_darkcord::host().read().config().get_str("messageLogger", "deleteStyle", "text");
                row = row.child(
                    compact_btn("dc-cfg-ml-ds", format!("deleteStyle: {ds}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("messageLogger", "deleteStyle", "text");
                            let next = if cur == "text" { "overlay" } else { "text" };
                            h.config_mut().set_value("messageLogger", "deleteStyle", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                for (k, def) in [
                    ("logDeletes", true),
                    ("collapseDeleted", false),
                    ("logEdits", true),
                    ("inlineEdits", true),
                    ("ignoreSelfEdits", false),
                    ("showEditDiffs", false),
                    ("separatedDiffs", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("messageLogger", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-ml-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Primary } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("messageLogger", k, def);
                            h.config_mut().set_value("messageLogger", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let ic = !phoenix_darkcord::host().read().config().get_str("messageLogger", "ignoreChannels", "").is_empty();
                let ig = !phoenix_darkcord::host().read().config().get_str("messageLogger", "ignoreGuilds", "").is_empty();
                row = row.child(div().text_xs().text_color(text_muted).child(format!(
                    "ignoreChannels: {} | ignoreGuilds: {}",
                    if ic { "set" } else { "empty" },
                    if ig { "set" } else { "empty" },
                )));
                panel = panel.child(row);
            } else if sel_id == "mullvadDNS" {
                let mut row = div().flex().flex_row().flex_wrap().gap_1();
                let prof = phoenix_darkcord::host().read().config().get_str("mullvadDNS", "dnsProfile", "base");
                row = row.child(
                    compact_btn("dc-cfg-mdns-prof", format!("dnsProfile: {prof}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("mullvadDNS", "dnsProfile", "base");
                            let next = match cur.as_str() { "dns" => "adblock", "adblock" => "base", "base" => "extended", "extended" => "family", "family" => "all", _ => "dns" };
                            h.config_mut().set_value("mullvadDNS", "dnsProfile", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let rmode = phoenix_darkcord::host().read().config().get_str("mullvadDNS", "resolverMode", "auto");
                row = row.child(
                    compact_btn("dc-cfg-mdns-mode", format!("resolverMode: {rmode}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("mullvadDNS", "resolverMode", "auto");
                            let next = match cur.as_str() { "auto" => "doh", "doh" => "plain", _ => "auto" };
                            h.config_mut().set_value("mullvadDNS", "resolverMode", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let ll = phoenix_darkcord::host().read().config().get_str("mullvadDNS", "logLevel", "info");
                row = row.child(
                    compact_btn("dc-cfg-mdns-ll", format!("logLevel: {ll}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("mullvadDNS", "logLevel", "info");
                            let next = match cur.as_str() { "verbose" => "info", "info" => "warn", "warn" => "error", _ => "verbose" };
                            h.config_mut().set_value("mullvadDNS", "logLevel", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                for (k, def) in [
                    ("preferIPv6", false),
                    ("rewriteFetch", false),
                    ("preloadOnStart", true),
                    ("autoStart", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("mullvadDNS", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-mdns-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Primary } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("mullvadDNS", k, def);
                            h.config_mut().set_value("mullvadDNS", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let cm = phoenix_darkcord::host().read().config().get_usize("mullvadDNS", "cacheMinutes", 10);
                let rt = phoenix_darkcord::host().read().config().get_usize("mullvadDNS", "requestTimeoutMs", 3000);
                let td_count = phoenix_darkcord::host().read().config().get_str("mullvadDNS", "trackedDomains", "").lines().filter(|s| !s.trim().is_empty()).count();
                row = row
                    .child(
                        compact_btn("dc-cfg-mdns-cm", format!("cacheMinutes: {cm}m"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_usize("mullvadDNS", "cacheMinutes", 10);
                                let next = match cur { 5 => 10, 10 => 30, 30 => 60, _ => 5 };
                                h.config_mut().set_value("mullvadDNS", "cacheMinutes", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn("dc-cfg-mdns-rt", format!("requestTimeoutMs: {rt}ms"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_usize("mullvadDNS", "requestTimeoutMs", 3000);
                                let next = match cur { 1500 => 3000, 3000 => 5000, 5000 => 10000, _ => 1500 };
                                h.config_mut().set_value("mullvadDNS", "requestTimeoutMs", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(div().text_xs().text_color(text_muted).child(format!("trackedDomains: {td_count}")));
                panel = panel.child(row);
            } else if sel_id == "noDMWhileStreaming" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, label, def) in [
                    ("hideGroups", "hideGroups", false),
                    ("debugMode", "debugMode", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("noDMWhileStreaming", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-ndm-{k}")),
                            format!("{label}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("noDMWhileStreaming", k, def);
                            h.config_mut().set_value("noDMWhileStreaming", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "privateSearchEngine.desktop" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let se = phoenix_darkcord::host().read().config().get_str("privateSearchEngine.desktop", "searchEngine", "qwant");
                row = row.child(
                    compact_btn("dc-cfg-pse-se", format!("searchEngine: {se}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("privateSearchEngine.desktop", "searchEngine", "qwant");
                            let next = match cur.as_str() { "qwant" => "searloc", "searloc" => "araa", "araa" => "degoog", "degoog" => "heexy", _ => "qwant" };
                            h.config_mut().set_value("privateSearchEngine.desktop", "searchEngine", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let fm = phoenix_darkcord::host().read().config().get_str("privateSearchEngine.desktop", "fingerprintMode", "semiRandom");
                row = row.child(
                    compact_btn("dc-cfg-pse-fm", format!("fingerprintMode: {fm}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("privateSearchEngine.desktop", "fingerprintMode", "semiRandom");
                            let next = match cur.as_str() { "semiRandom" => "random", "random" => "unique", _ => "semiRandom" };
                            h.config_mut().set_value("privateSearchEngine.desktop", "fingerprintMode", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let dns = phoenix_darkcord::host().read().config().get_str("privateSearchEngine.desktop", "mullvadDnsProfile", "base");
                row = row.child(
                    compact_btn("dc-cfg-pse-dns", format!("mullvadDnsProfile: {dns}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("privateSearchEngine.desktop", "mullvadDnsProfile", "base");
                            let next = match cur.as_str() { "base" => "dns", "dns" => "adblock", "adblock" => "extended", "extended" => "family", "family" => "all", _ => "base" };
                            h.config_mut().set_value("privateSearchEngine.desktop", "mullvadDnsProfile", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                for (k, label, def) in [
                    ("hardenFingerprinting", "hardenFingerprinting", true),
                    ("spoofBrowserInfo", "spoofBrowserInfo", false),
                    ("blockTrackers", "blockTrackers", true),
                    ("antiPopups", "antiPopups", true),
                    ("loadUblockOrigin", "loadUblockOrigin", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("privateSearchEngine.desktop", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-pse-{k}")),
                            format!("{label}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("privateSearchEngine.desktop", k, def);
                            h.config_mut().set_value("privateSearchEngine.desktop", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let ext = phoenix_darkcord::host().read().config().get_str("privateSearchEngine.desktop", "unpackedExtensionPath", "");
                row = row.child(div().text_xs().text_color(text_muted).child(format!("unpackedExtensionPath: {}", if ext.is_empty() { "empty" } else { "set" })));
                panel = panel.child(row);
            } else if sel_id == "screenShareAlert" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, label, def) in [
                    ("notifyScreenshare", "notifyScreenshare", true),
                    ("notifyCamera", "notifyCamera", false),
                    ("ignoreSelf", "ignoreSelf", true),
                    ("onlyCurrentChannel", "onlyCurrentChannel", true),
                    ("permanent", "permanent", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("screenShareAlert", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-ssa-{k}")),
                            format!("{label}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("screenShareAlert", k, def);
                            h.config_mut().set_value("screenShareAlert", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let cd = phoenix_darkcord::host().read().config().get_usize("screenShareAlert", "cooldownSeconds", 30);
                row = row.child(
                    compact_btn("dc-cfg-ssa-cd", format!("cooldownSeconds: {cd}s"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("screenShareAlert", "cooldownSeconds", 30);
                            let next = match cur { 0 => 15, 15 => 30, 30 => 60, 60 => 120, _ => 0 };
                            h.config_mut().set_value("screenShareAlert", "cooldownSeconds", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "sendTrail" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let pt = phoenix_darkcord::host().read().config().get_str("sendTrail", "purgeTarget", "all");
                let pd = phoenix_darkcord::host().read().config().get_bool("sendTrail", "protectAllDms", false);
                let ch_count = phoenix_darkcord::host().read().config().get_str("sendTrail", "protectedDmChannels", "").split(',').filter(|s| !s.trim().is_empty()).count();
                let u_count = phoenix_darkcord::host().read().config().get_str("sendTrail", "protectedDmUserIds", "").split(',').filter(|s| !s.trim().is_empty()).count();
                row = row
                    .child(
                        compact_btn("dc-cfg-st-pt", format!("purgeTarget: {pt}"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_str("sendTrail", "purgeTarget", "all");
                                let next = match cur.as_str() { "all" => "dms", "dms" => "servers", _ => "all" };
                                h.config_mut().set_value("sendTrail", "purgeTarget", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn(
                            "dc-cfg-st-pd",
                            format!("protectAllDms: {}", if pd { "ON" } else { "OFF" }),
                            if pd { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("sendTrail", "protectAllDms", false);
                            h.config_mut().set_value("sendTrail", "protectAllDms", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    )
                    .child(div().text_xs().text_color(text_muted).child(format!("protectedDmChannels: {ch_count} | protectedDmUserIds: {u_count}")));
                panel = panel.child(row);
            } else if sel_id == "sharePerms" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let su_raw = phoenix_darkcord::host().read().config().get_str("sharePerms", "sharedUsers", "[]");
                let su_count = serde_json::from_str::<serde_json::Value>(&su_raw).ok().and_then(|v| v.as_array().map(|a| a.len())).unwrap_or(0);
                let lg_raw = phoenix_darkcord::host().read().config().get_str("sharePerms", "logs", "[]");
                let lg_count = serde_json::from_str::<serde_json::Value>(&lg_raw).ok().and_then(|v| v.as_array().map(|a| a.len())).unwrap_or(0);
                row = row
                    .child(div().text_xs().text_color(text_muted).child(format!("sharedUsers: {su_count} | logs: {lg_count}")))
                    .child(
                        compact_btn("dc-cfg-sp-clear-su", "Clear sharedUsers", BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                h.config_mut().set_value("sharePerms", "sharedUsers", serde_json::json!("[]"));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn("dc-cfg-sp-clear-lg", "Clear logs", BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                h.config_mut().set_value("sharePerms", "logs", serde_json::json!("[]"));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    );
                panel = panel.child(row);
            } else if sel_id == "silentCall" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, label, def) in [
                    ("silenceGroupCalls", "silenceGroupCalls", true),
                    ("silenceDMCalls", "silenceDMCalls", false),
                    ("debugLogs", "debugLogs", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("silentCall", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-sc-{k}")),
                            format!("{label}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("silentCall", k, def);
                            h.config_mut().set_value("silentCall", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "smartPingFilters" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let bm = phoenix_darkcord::host().read().config().get_str("smartPingFilters", "blockMode", "silent");
                let be = phoenix_darkcord::host().read().config().get_bool("smartPingFilters", "blockEveryone", false);
                let kw_count = phoenix_darkcord::host().read().config().get_str("smartPingFilters", "blockedKeywords", "").split(',').filter(|s| !s.trim().is_empty()).count();
                let bu_count = phoenix_darkcord::host().read().config().get_str("smartPingFilters", "blockedUsers", "").split(',').filter(|s| !s.trim().is_empty()).count();
                row = row
                    .child(
                        compact_btn("dc-cfg-spf-bm", format!("blockMode: {bm}"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_str("smartPingFilters", "blockMode", "silent");
                                let next = if cur == "silent" { "ghost" } else { "silent" };
                                h.config_mut().set_value("smartPingFilters", "blockMode", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn(
                            "dc-cfg-spf-be",
                            format!("blockEveryone: {}", if be { "ON" } else { "OFF" }),
                            if be { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("smartPingFilters", "blockEveryone", false);
                            h.config_mut().set_value("smartPingFilters", "blockEveryone", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    )
                    .child(div().text_xs().text_color(text_muted).child(format!("blockedKeywords: {kw_count} | blockedUsers: {bu_count}")));
                panel = panel.child(row);
            } else if sel_id == "staffDetector" {
                // Notifications
                panel = panel.child(div().text_xs().text_color(text_primary).child("Notifications"));
                let mut r_notif = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("showToasts", true),
                    ("showNotifications", false),
                    ("notifyAlreadyInVc", true),
                    ("enableLogs", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("staffDetector", k, def);
                    r_notif = r_notif.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-sd-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("staffDetector", k, def);
                            h.config_mut().set_value("staffDetector", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(r_notif);
                // Sounds
                panel = panel.child(div().text_xs().text_color(text_primary).child("Sounds"));
                let mut r_snd = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("enableSounds", true),
                    ("useCustomSounds", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("staffDetector", k, def);
                    r_snd = r_snd.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-sd-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("staffDetector", k, def);
                            h.config_mut().set_value("staffDetector", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let sv = phoenix_darkcord::host().read().config().get_value("staffDetector", "soundVolume").and_then(|v| v.as_f64()).unwrap_or(0.36);
                let j_url = !phoenix_darkcord::host().read().config().get_str("staffDetector", "customJoinSound", "").is_empty();
                let l_url = !phoenix_darkcord::host().read().config().get_str("staffDetector", "customLeaveSound", "").is_empty();
                let j_dat = !phoenix_darkcord::host().read().config().get_str("staffDetector", "customJoinSoundData", "").is_empty();
                let l_dat = !phoenix_darkcord::host().read().config().get_str("staffDetector", "customLeaveSoundData", "").is_empty();
                let j_name = phoenix_darkcord::host().read().config().get_str("staffDetector", "customJoinSoundDataName", "");
                let l_name = phoenix_darkcord::host().read().config().get_str("staffDetector", "customLeaveSoundDataName", "");
                r_snd = r_snd
                    .child(
                        compact_btn("dc-cfg-sd-sv", format!("soundVolume: {:.2}", sv), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_value("staffDetector", "soundVolume").and_then(|v| v.as_f64()).unwrap_or(0.36);
                                let next = if cur < 0.2 { 0.36 } else if cur < 0.5 { 0.65 } else if cur < 0.85 { 1.0 } else { 0.0 };
                                h.config_mut().set_value("staffDetector", "soundVolume", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(div().text_xs().text_color(text_muted).child(format!(
                        "customJoinSound: {} | upload: {} ({}) | customLeaveSound: {} | upload: {} ({})",
                        if j_url { "set" } else { "default" },
                        if j_dat { "set" } else { "none" },
                        if j_name.is_empty() { "none" } else { j_name.as_str() },
                        if l_url { "set" } else { "default" },
                        if l_dat { "set" } else { "none" },
                        if l_name.is_empty() { "none" } else { l_name.as_str() },
                    )));
                panel = panel.child(r_snd);
                // Server & User Filter
                panel = panel.child(div().text_xs().text_color(text_primary).child("Server Filter / User Filter"));
                let sfm = phoenix_darkcord::host().read().config().get_str("staffDetector", "serverFilterMode", "none");
                let si_set = !phoenix_darkcord::host().read().config().get_str("staffDetector", "serverIncludeIds", "").is_empty();
                let se_set = !phoenix_darkcord::host().read().config().get_str("staffDetector", "serverExcludeIds", "").is_empty();
                let ui_set = !phoenix_darkcord::host().read().config().get_str("staffDetector", "userIncludeIds", "").is_empty();
                let ue_set = !phoenix_darkcord::host().read().config().get_str("staffDetector", "userExcludeIds", "").is_empty();
                let r_flt = div().flex().flex_row().flex_wrap().gap_2().items_center()
                    .child(
                        compact_btn("dc-cfg-sd-sfm", format!("serverFilterMode: {sfm}"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_str("staffDetector", "serverFilterMode", "none");
                                let next = match cur.as_str() { "none" => "include", "include" => "exclude", _ => "none" };
                                h.config_mut().set_value("staffDetector", "serverFilterMode", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(div().text_xs().text_color(text_muted).child(format!(
                        "serverIncludeIds: {} | serverExcludeIds: {} | userIncludeIds: {} | userExcludeIds: {}",
                        if si_set { "set" } else { "empty" },
                        if se_set { "set" } else { "empty" },
                        if ui_set { "set" } else { "empty" },
                        if ue_set { "set" } else { "empty" },
                    )));
                panel = panel.child(r_flt);
                // Detected Permissions
                panel = panel.child(div().text_xs().text_color(text_primary).child("Detected Permissions"));
                let mut r_perms = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("adminPermission", true),
                    ("manageGuildPermission", true),
                    ("manageChannelsPermission", true),
                    ("manageRolesPermission", true),
                    ("manageNicknamesPermission", false),
                    ("manageMessagesPermission", true),
                    ("kickMembersPermission", true),
                    ("banMembersPermission", true),
                    ("moderateMembersPermission", true),
                    ("moveMembersPermission", true),
                    ("muteMembersPermission", true),
                    ("deafenMembersPermission", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("staffDetector", k, def);
                    r_perms = r_perms.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-sd-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("staffDetector", k, def);
                            h.config_mut().set_value("staffDetector", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(r_perms);
            } else if sel_id == "statusCycler" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let ri = phoenix_darkcord::host().read().config().get_usize("statusCycler", "rotationInterval", 10);
                let sl_delay = phoenix_darkcord::host().read().config().get_usize("statusCycler", "spotifyLyricsUpdateDelay", 0);
                let p_count = phoenix_darkcord::host().read().config().get_str("statusCycler", "phrases", "").lines().filter(|s| !s.trim().is_empty()).count();
                let e_count = phoenix_darkcord::host().read().config().get_str("statusCycler", "emojis", "").lines().filter(|s| !s.trim().is_empty()).count();
                row = row
                    .child(
                        compact_btn("dc-cfg-scyc-ri", format!("rotationInterval: {ri}s"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_usize("statusCycler", "rotationInterval", 10);
                                let next = match cur { 5 => 10, 10 => 20, 20 => 30, 30 => 60, _ => 5 };
                                h.config_mut().set_value("statusCycler", "rotationInterval", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn("dc-cfg-scyc-sld", format!("spotifyLyricsUpdateDelay: {sl_delay}s"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_usize("statusCycler", "spotifyLyricsUpdateDelay", 0);
                                let next = match cur { 0 => 2, 2 => 5, 5 => 10, _ => 0 };
                                h.config_mut().set_value("statusCycler", "spotifyLyricsUpdateDelay", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    );
                for (k, def) in [
                    ("useSpotifyLyrics", false),
                    ("prioritizePhrases", false),
                    ("humanizeSpotifyLyricsDelay", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("statusCycler", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-scyc-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("statusCycler", k, def);
                            h.config_mut().set_value("statusCycler", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                row = row
                    .child(
                        compact_btn("dc-cfg-scyc-import", "Open Config Folder (importFile)", BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, _cx| {
                                let dir = phoenix_darkcord::darkcord_data_dir();
                                let _ = phoenix_darkcord::open_folder_in_os(&dir);
                            })),
                    )
                    .child(div().text_xs().text_color(text_muted).child(format!("phrases: {p_count} | emojis: {e_count} | spicetifyInstaller: desktop")));
                panel = panel.child(row);
            } else if sel_id == "typingFriends" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("showFriendsSection", true),
                    ("showGuildIcons", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("typingFriends", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-tf-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("typingFriends", k, def);
                            h.config_mut().set_value("typingFriends", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let tt = phoenix_darkcord::host().read().config().get_usize("typingFriends", "typingTimeout", 9000);
                let ox = phoenix_darkcord::host().read().config().get_value("typingFriends", "iconHorizontalOffset").and_then(|v| v.as_i64()).unwrap_or(0);
                row = row
                    .child(
                        compact_btn("dc-cfg-tf-tt", format!("typingTimeout: {tt}ms"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_usize("typingFriends", "typingTimeout", 9000);
                                let next = match cur { 5000 => 9000, 9000 => 15000, 15000 => 30000, _ => 5000 };
                                h.config_mut().set_value("typingFriends", "typingTimeout", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn("dc-cfg-tf-ox", format!("iconHorizontalOffset: {ox}px"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_value("typingFriends", "iconHorizontalOffset").and_then(|v| v.as_i64()).unwrap_or(0);
                                let next = match cur { 0 => 4, 4 => 8, 8 => -4, -4 => -8, _ => 0 };
                                h.config_mut().set_value("typingFriends", "iconHorizontalOffset", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    );
                panel = panel.child(row);
            } else if sel_id == "voiceHighQuality" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let ab = phoenix_darkcord::host().read().config().get_usize("voiceHighQuality", "audioBitrate", 510);
                row = row.child(
                    compact_btn("dc-cfg-vhq-ab", format!("audioBitrate: {ab}kbps"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("voiceHighQuality", "audioBitrate", 510);
                            let next = match cur {
                                64 => 96, 96 => 128, 128 => 192, 192 => 256,
                                256 => 320, 320 => 384, 384 => 448, 448 => 510, _ => 64,
                            };
                            h.config_mut().set_value("voiceHighQuality", "audioBitrate", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                for (k, def) in [
                    ("enableKrispNoiseSuppression", false),
                    ("enableEchoCancellation", false),
                    ("enableAutoGainControl", false),
                    ("prioritizeAudioQuality", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("voiceHighQuality", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-vhq-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("voiceHighQuality", k, def);
                            h.config_mut().set_value("voiceHighQuality", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "webCordHardened" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let ice = phoenix_darkcord::host().read().config().get_str("webCordHardened", "webRtcIcePolicy", "relay");
                row = row.child(
                    compact_btn("dc-cfg-wch-ice", format!("webRtcIcePolicy: {ice}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("webCordHardened", "webRtcIcePolicy", "relay");
                            let next = if cur == "relay" { "all" } else { "relay" };
                            h.config_mut().set_value("webCordHardened", "webRtcIcePolicy", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                for (k, def) in [
                    ("blockTelemetry", true),
                    ("blockSentry", true),
                    ("blockFingerprinting", true),
                    ("allowDeviceEnumeration", false),
                    ("blockNotifications", true),
                    ("blockUnsafeExternalProtocols", true),
                    ("hideDownloadNag", true),
                    ("stripTrackingParams", true),
                    ("protectAuthHeaders", true),
                    ("logBlockedRequests", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("webCordHardened", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-wch-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("webCordHardened", k, def);
                            h.config_mut().set_value("webCordHardened", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "zeroWidthSanitizer" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("sanitizeOutgoing", true),
                    ("sanitizeEdits", true),
                    ("showToastOnDetection", true),
                    ("verboseLogs", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("zeroWidthSanitizer", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-zws-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("zeroWidthSanitizer", k, def);
                            h.config_mut().set_value("zeroWidthSanitizer", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "passcodeLock" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let ct = phoenix_darkcord::host().read().config().get_str("passcodeLock", "codeType", "4-digit");
                let al = phoenix_darkcord::host().read().config().get_usize("passcodeLock", "autolockSeconds", 0);
                let kb = phoenix_darkcord::host().read().config().get_str("passcodeLock", "keybind", "control+l");
                row = row
                    .child(
                        compact_btn("dc-cfg-pl-ct", format!("codeType: {ct}"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_str("passcodeLock", "codeType", "4-digit");
                                let next = match cur.as_str() { "4-digit" => "6-digit", "6-digit" => "custom-numeric", _ => "4-digit" };
                                h.config_mut().set_value("passcodeLock", "codeType", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn("dc-cfg-pl-al", format!("autolockSeconds: {al}s"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_usize("passcodeLock", "autolockSeconds", 0);
                                let next = match cur { 0 => 60, 60 => 300, 300 => 3600, 3600 => 18000, _ => 0 };
                                h.config_mut().set_value("passcodeLock", "autolockSeconds", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    );
                for (k, def) in [
                    ("lockOnStartup", true),
                    ("highlightButtons", false),
                    ("hideNotifications", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("passcodeLock", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-pl-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("passcodeLock", k, def);
                            h.config_mut().set_value("passcodeLock", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                row = row.child(div().text_xs().text_color(text_muted).child(format!("keybind: {kb}")));
                panel = panel.child(row);
            } else if sel_id == "platformSpoofer" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let plat = phoenix_darkcord::host().read().config().get_str("platformSpoofer", "platform", "desktop");
                row = row.child(
                    compact_btn("dc-cfg-ps-plat", format!("platform: {plat}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("platformSpoofer", "platform", "desktop");
                            let next = match cur.as_str() {
                                "desktop" => "web",
                                "web" => "android",
                                "android" => "ios",
                                "ios" => "xbox",
                                "xbox" => "playstation",
                                "playstation" => "vr",
                                _ => "desktop",
                            };
                            h.config_mut().set_value("platformSpoofer", "platform", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "cursorMacOS" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let st = phoenix_darkcord::host().read().config().get_str("cursorMacOS", "style", "modern_shadow");
                let sz = phoenix_darkcord::host().read().config().get_str("cursorMacOS", "size", "normal");
                row = row
                    .child(
                        compact_btn("dc-cfg-cmac-style", format!("style: {st}"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_str("cursorMacOS", "style", "modern_shadow");
                                let next = match cur.as_str() {
                                    "modern_shadow" => "modern_no_shadow",
                                    "modern_no_shadow" => "classic_shadow",
                                    "classic_shadow" => "classic_no_shadow",
                                    _ => "modern_shadow",
                                };
                                h.config_mut().set_value("cursorMacOS", "style", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn("dc-cfg-cmac-size", format!("size: {sz}"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_str("cursorMacOS", "size", "normal");
                                let next = match cur.as_str() {
                                    "normal" => "large",
                                    "large" => "xl",
                                    _ => "normal",
                                };
                                h.config_mut().set_value("cursorMacOS", "size", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    );
                panel = panel.child(row);
            } else if sel_id == "darkosQualityOfLife" {
                let on = phoenix_darkcord::host().read().config().get_bool("darkosQualityOfLife", "unmirrorSelfCamera", true);
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center().child(
                    compact_btn(
                        "dc-cfg-dqol-unmirror",
                        format!("unmirrorSelfCamera: {}", if on { "ON" } else { "OFF" }),
                        if on { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("darkosQualityOfLife", "unmirrorSelfCamera", true);
                        h.config_mut().set_value("darkosQualityOfLife", "unmirrorSelfCamera", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "platformIndicators" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("list", true),
                    ("profiles", true),
                    ("messages", true),
                    ("colorMobileIndicator", true),
                    ("showBots", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("platformIndicators", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-pi-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("platformIndicators", k, def);
                            h.config_mut().set_value("platformIndicators", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let ci = phoenix_darkcord::host().read().config().get_str("platformIndicators", "ConsoleIcon", "equicord");
                row = row.child(
                    compact_btn("dc-cfg-pi-console", format!("ConsoleIcon: {ci}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("platformIndicators", "ConsoleIcon", "equicord");
                            let next = match cur.as_str() { "equicord" => "suncord", "suncord" => "vencord", _ => "equicord" };
                            h.config_mut().set_value("platformIndicators", "ConsoleIcon", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "privateBrowser" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let se = phoenix_darkcord::host().read().config().get_str("privateBrowser", "searchEngine", "duckduckgo");
                row = row.child(
                    compact_btn("dc-cfg-pb-se", format!("searchEngine: {se}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("privateBrowser", "searchEngine", "duckduckgo");
                            let next = match cur.as_str() {
                                "duckduckgo" => "google",
                                "google" => "brave",
                                "brave" => "bing",
                                "bing" => "yahoo",
                                _ => "duckduckgo",
                            };
                            h.config_mut().set_value("privateBrowser", "searchEngine", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                for (k, def) in [
                    ("saveData", false),
                    ("persistTabs", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("privateBrowser", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-pb-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("privateBrowser", k, def);
                            h.config_mut().set_value("privateBrowser", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "serverBadges" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let pb = phoenix_darkcord::host().read().config().get_bool("serverBadges", "profileBadge", true);
                let ov_count = phoenix_darkcord::host().read().config().get_value("serverBadges", "overrides").and_then(|v| v.as_object().map(|m| m.len())).unwrap_or(0);
                row = row
                    .child(
                        compact_btn(
                            "dc-cfg-sb-pb",
                            format!("profileBadge: {}", if pb { "ON" } else { "OFF" }),
                            if pb { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("serverBadges", "profileBadge", true);
                            h.config_mut().set_value("serverBadges", "profileBadge", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    )
                    .child(div().text_xs().text_color(text_muted).child(format!("overrides: {ov_count} | manageServers: configured")))
                    .child(
                        compact_btn("dc-cfg-sb-clear", "Clear overrides", BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                h.config_mut().set_value("serverBadges", "overrides", serde_json::json!({}));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    );
                panel = panel.child(row);
            } else if sel_id == "eventLogs" {
                let pl_count = phoenix_darkcord::host().read().config().get_value("eventLogs", "persistentLogs").and_then(|v| v.as_array().map(|a| a.len())).unwrap_or(0);
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center()
                    .child(div().text_xs().text_color(text_muted).child(format!("persistentLogs: {pl_count}")))
                    .child(
                        compact_btn("dc-cfg-el-clear", "Clear persistentLogs", BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                h.config_mut().set_value("eventLogs", "persistentLogs", serde_json::json!([]));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    );
                panel = panel.child(row);
            } else if sel_id == "leaveAllServers" {
                let on = phoenix_darkcord::host().read().config().get_bool("leaveAllServers", "safeMode", true);
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center().child(
                    compact_btn(
                        "dc-cfg-las-safe",
                        format!("safeMode: {}", if on { "ON" } else { "OFF" }),
                        if on { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("leaveAllServers", "safeMode", true);
                        h.config_mut().set_value("leaveAllServers", "safeMode", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "optimisations" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("disableSpringAnimations", true),
                    ("disableTypingDots", true),
                    ("noGifAvatars", true),
                    ("noAnimatedEmoji", false),
                    ("noStickers", false),
                    ("noActivities", false),
                    ("noVideoAutoplay", false),
                    ("noSoundboardPreview", true),
                    ("limitMsgCache", true),
                    ("reduceFpsBackground", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("optimisations", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-opt-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("optimisations", k, def);
                            h.config_mut().set_value("optimisations", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "serverCloner" {
                let cur_ms = phoenix_darkcord::host()
                    .read()
                    .config()
                    .get_value("serverCloner", "rateLimitMs")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);
                let rate_opts: &[(u64, &str)] = &[
                    (0, "Default (300-500ms)"),
                    (1000, "1s"),
                    (2000, "2s"),
                    (3000, "3s"),
                    (5000, "5s"),
                    (7000, "7s"),
                    (10000, "10s"),
                ];
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center()
                    .child(div().text_xs().text_color(text_muted).child("Rate limit:"));
                for &(ms, label) in rate_opts {
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-scl-rl-{ms}")),
                            label.to_string(),
                            if cur_ms == ms { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            h.config_mut().set_value("serverCloner", "rateLimitMs", serde_json::json!(ms));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                row = row.child(
                    compact_btn("dc-cfg-scl-dir", "Open Config Folder", BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, _cx| {
                            let dir = phoenix_darkcord::darkcord_data_dir();
                            let _ = phoenix_darkcord::open_folder_in_os(&dir);
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "showHiddenChannels" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let cs = phoenix_darkcord::host().read().config().get_str("showHiddenChannels", "channelStyle", "Classic");
                let sm = phoenix_darkcord::host().read().config().get_str("showHiddenChannels", "showMode", "LockIcon");
                let dd = phoenix_darkcord::host().read().config().get_bool("showHiddenChannels", "defaultAllowedUsersAndRolesDropdownState", true);
                row = row
                    .child(
                        compact_btn("dc-cfg-shc-cs", format!("channelStyle: {cs}"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_str("showHiddenChannels", "channelStyle", "Classic");
                                let next = match cur.as_str() {
                                    "Classic" => "Muted",
                                    "Muted" => "Unread",
                                    "Unread" => "MutedUnread",
                                    _ => "Classic",
                                };
                                h.config_mut().set_value("showHiddenChannels", "channelStyle", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn("dc-cfg-shc-sm", format!("showMode: {sm}"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_str("showHiddenChannels", "showMode", "LockIcon");
                                let next = match cur.as_str() {
                                    "LockIcon" => "EyeIconRight",
                                    "EyeIconRight" => "LockIconRight",
                                    _ => "LockIcon",
                                };
                                h.config_mut().set_value("showHiddenChannels", "showMode", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn(
                            "dc-cfg-shc-dd",
                            format!("defaultAllowedUsersAndRolesDropdownState: {}", if dd { "ON" } else { "OFF" }),
                            if dd { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("showHiddenChannels", "defaultAllowedUsersAndRolesDropdownState", true);
                            h.config_mut().set_value("showHiddenChannels", "defaultAllowedUsersAndRolesDropdownState", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                panel = panel.child(row);
            } else if sel_id == "soundPad" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let vol = phoenix_darkcord::host().read().config().get_usize("soundPad", "volume", 80);
                let mv = phoenix_darkcord::host().read().config().get_usize("soundPad", "microphoneVolume", 100);
                let mon = phoenix_darkcord::host().read().config().get_bool("soundPad", "monitorLocally", true);
                let in_dev = phoenix_darkcord::host().read().config().get_str("soundPad", "inputDeviceId", "default");
                let out_dev = phoenix_darkcord::host().read().config().get_str("soundPad", "outputDeviceId", "default");
                row = row
                    .child(
                        compact_btn("dc-cfg-spad-vol", format!("volume: {vol}%"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_usize("soundPad", "volume", 80);
                                let next = match cur { 0 => 20, 20 => 40, 40 => 60, 60 => 80, 80 => 100, _ => 0 };
                                h.config_mut().set_value("soundPad", "volume", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn("dc-cfg-spad-mv", format!("microphoneVolume: {mv}%"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_usize("soundPad", "microphoneVolume", 100);
                                let next = match cur { 0 => 25, 25 => 50, 50 => 75, 75 => 100, _ => 0 };
                                h.config_mut().set_value("soundPad", "microphoneVolume", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn(
                            "dc-cfg-spad-mon",
                            format!("monitorLocally: {}", if mon { "ON" } else { "OFF" }),
                            if mon { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("soundPad", "monitorLocally", true);
                            h.config_mut().set_value("soundPad", "monitorLocally", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    )
                    .child(div().text_xs().text_color(text_muted).child(format!("inputDeviceId: {in_dev} | outputDeviceId: {out_dev}")));
                panel = panel.child(row);
            } else if sel_id == "stereoInstaller.desktop" {
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center()
                    .child(div().text_xs().text_color(text_muted).child("installer: desktop stereo audio helper"))
                    .child(
                        compact_btn("dc-cfg-sti-dir", "Open Config Folder", BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, _cx| {
                                let dir = phoenix_darkcord::darkcord_data_dir();
                                let _ = phoenix_darkcord::open_folder_in_os(&dir);
                            })),
                    );
                panel = panel.child(row);
            } else if sel_id == "tokenImporter" {
                let on = phoenix_darkcord::host().read().config().get_bool("tokenImporter", "autoScanOnStartup", false);
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center().child(
                    compact_btn(
                        "dc-cfg-ti-auto",
                        format!("autoScanOnStartup: {}", if on { "ON" } else { "OFF" }),
                        if on { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("tokenImporter", "autoScanOnStartup", false);
                        h.config_mut().set_value("tokenImporter", "autoScanOnStartup", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "unlockEmoji" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let es = phoenix_darkcord::host().read().config().get_usize("unlockEmoji", "emojiSize", 48);
                let ss = phoenix_darkcord::host().read().config().get_usize("unlockEmoji", "stickerSize", 160);
                let hlt = phoenix_darkcord::host().read().config().get_str("unlockEmoji", "hyperLinkText", "{{NAME}}");
                row = row
                    .child(
                        compact_btn("dc-cfg-ue-es", format!("emojiSize: {es}px"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_usize("unlockEmoji", "emojiSize", 48);
                                let next = match cur {
                                    32 => 48, 48 => 56, 56 => 64, 64 => 96,
                                    96 => 128, 128 => 160, 160 => 256, 256 => 512, _ => 32,
                                };
                                h.config_mut().set_value("unlockEmoji", "emojiSize", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn("dc-cfg-ue-ss", format!("stickerSize: {ss}px"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_usize("unlockEmoji", "stickerSize", 160);
                                let next = match cur { 32 => 64, 64 => 128, 128 => 160, 160 => 256, 256 => 512, _ => 32 };
                                h.config_mut().set_value("unlockEmoji", "stickerSize", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    );
                for (k, def) in [
                    ("enableEmojiBypass", true),
                    ("transformEmojis", true),
                    ("enableStickerBypass", true),
                    ("transformStickers", true),
                    ("transformCompoundSentence", false),
                    ("enableStreamQualityBypass", true),
                    ("useHyperLinks", true),
                    ("disableEmbedPermissionCheck", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("unlockEmoji", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-ue-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("unlockEmoji", k, def);
                            h.config_mut().set_value("unlockEmoji", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                row = row.child(div().text_xs().text_color(text_muted).child(format!("hyperLinkText: {hlt}")));
                panel = panel.child(row);
            } else if sel_id == "whosWatching" {
                let on = phoenix_darkcord::host().read().config().get_bool("whosWatching", "showPanel", true);
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center().child(
                    compact_btn(
                        "dc-cfg-ww-panel",
                        format!("showPanel: {}", if on { "ON" } else { "OFF" }),
                        if on { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("whosWatching", "showPanel", true);
                        h.config_mut().set_value("whosWatching", "showPanel", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "accountPanelServerProfile" {
                let on = phoenix_darkcord::host().read().config().get_bool("accountPanelServerProfile", "prioritizeServerProfile", false);
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center().child(
                    compact_btn(
                        "dc-cfg-apsp-psp",
                        format!("prioritizeServerProfile: {}", if on { "ON" } else { "OFF" }),
                        if on { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("accountPanelServerProfile", "prioritizeServerProfile", false);
                        h.config_mut().set_value("accountPanelServerProfile", "prioritizeServerProfile", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "advancedPermissions" {
                let sc = phoenix_darkcord::host().read().config().get_str("advancedPermissions", "simplifiedCard", "hide");
                let cbd = phoenix_darkcord::host().read().config().get_bool("advancedPermissions", "collapsedByDefault", false);
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center()
                    .child(
                        compact_btn("dc-cfg-advp-sc", format!("simplifiedCard: {sc}"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_str("advancedPermissions", "simplifiedCard", "hide");
                                let next = match cur.as_str() { "hide" => "collapse", "collapse" => "show", _ => "hide" };
                                h.config_mut().set_value("advancedPermissions", "simplifiedCard", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn(
                            "dc-cfg-advp-cbd",
                            format!("collapsedByDefault: {}", if cbd { "ON" } else { "OFF" }),
                            if cbd { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("advancedPermissions", "collapsedByDefault", false);
                            h.config_mut().set_value("advancedPermissions", "collapsedByDefault", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                panel = panel.child(row);
            } else if sel_id == "alwaysAnimate" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("icons", true),
                    ("statusEmojis", true),
                    ("serverBanners", true),
                    ("nameplates", true),
                    ("roleGradients", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("alwaysAnimate", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-aa-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("alwaysAnimate", k, def);
                            h.config_mut().set_value("alwaysAnimate", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "alwaysExpandRoles" {
                let on = phoenix_darkcord::host().read().config().get_bool("alwaysExpandRoles", "hideArrow", false);
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center().child(
                    compact_btn(
                        "dc-cfg-aer-ha",
                        format!("hideArrow: {}", if on { "ON" } else { "OFF" }),
                        if on { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("alwaysExpandRoles", "hideArrow", false);
                        h.config_mut().set_value("alwaysExpandRoles", "hideArrow", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "alwaysTrust" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("domain", true),
                    ("file", true),
                    ("noDeleteSafety", true),
                    ("confirmModal", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("alwaysTrust", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-at-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("alwaysTrust", k, def);
                            h.config_mut().set_value("alwaysTrust", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "animalese" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let vol = phoenix_darkcord::host().read().config().get_value("animalese", "volume").and_then(|v| v.as_f64()).unwrap_or(0.5);
                let spd = phoenix_darkcord::host().read().config().get_value("animalese", "speed").and_then(|v| v.as_f64()).unwrap_or(1.0);
                let pit = phoenix_darkcord::host().read().config().get_value("animalese", "pitch").and_then(|v| v.as_f64()).unwrap_or(1.0);
                let mlen = phoenix_darkcord::host().read().config().get_usize("animalese", "messageLengthLimit", 50);
                let own = phoenix_darkcord::host().read().config().get_bool("animalese", "processOwnMessages", true);
                let sq = phoenix_darkcord::host().read().config().get_str("animalese", "soundQuality", "high");
                row = row
                    .child(
                        compact_btn("dc-cfg-ani-vol", format!("volume: {:.2}", vol), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_value("animalese", "volume").and_then(|v| v.as_f64()).unwrap_or(0.5);
                                let next = if cur < 0.2 { 0.25 } else if cur < 0.45 { 0.5 } else if cur < 0.7 { 0.75 } else if cur < 0.95 { 1.0 } else { 0.0 };
                                h.config_mut().set_value("animalese", "volume", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn("dc-cfg-ani-spd", format!("speed: {:.2}x", spd), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_value("animalese", "speed").and_then(|v| v.as_f64()).unwrap_or(1.0);
                                let next = if cur < 0.7 { 0.75 } else if cur < 0.95 { 1.0 } else if cur < 1.2 { 1.25 } else if cur < 1.45 { 1.5 } else { 0.5 };
                                h.config_mut().set_value("animalese", "speed", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn("dc-cfg-ani-pit", format!("pitch: {:.2}x", pit), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_value("animalese", "pitch").and_then(|v| v.as_f64()).unwrap_or(1.0);
                                let next = if cur < 0.9 { 1.0 } else if cur < 1.1 { 1.15 } else if cur < 1.3 { 1.35 } else if cur < 1.45 { 1.5 } else { 0.75 };
                                h.config_mut().set_value("animalese", "pitch", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn("dc-cfg-ani-mlen", format!("messageLengthLimit: {mlen}"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_usize("animalese", "messageLengthLimit", 50);
                                let next = match cur { 25 => 50, 50 => 100, 100 => 200, _ => 25 };
                                h.config_mut().set_value("animalese", "messageLengthLimit", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn(
                            "dc-cfg-ani-own",
                            format!("processOwnMessages: {}", if own { "ON" } else { "OFF" }),
                            if own { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("animalese", "processOwnMessages", true);
                            h.config_mut().set_value("animalese", "processOwnMessages", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    )
                    .child(
                        compact_btn("dc-cfg-ani-sq", format!("soundQuality: {sq}"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_str("animalese", "soundQuality", "high");
                                let next = match cur.as_str() { "high" => "med", "med" => "low", _ => "high" };
                                h.config_mut().set_value("animalese", "soundQuality", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    );
                panel = panel.child(row);
            } else if sel_id == "autoDndWhilePlaying.discordDesktop" {
                let st = phoenix_darkcord::host().read().config().get_str("autoDndWhilePlaying.discordDesktop", "statusToSet", "dnd");
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center().child(
                    compact_btn("dc-cfg-adnd-st", format!("statusToSet: {st}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("autoDndWhilePlaying.discordDesktop", "statusToSet", "dnd");
                            let next = match cur.as_str() { "online" => "idle", "idle" => "dnd", "dnd" => "invisible", _ => "online" };
                            h.config_mut().set_value("autoDndWhilePlaying.discordDesktop", "statusToSet", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "autoJumpToMessage" {
                let on = phoenix_darkcord::host().read().config().get_bool("autoJumpToMessage", "onlyWhenUnfocused", true);
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center().child(
                    compact_btn(
                        "dc-cfg-ajtm-owu",
                        format!("onlyWhenUnfocused: {}", if on { "ON" } else { "OFF" }),
                        if on { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("autoJumpToMessage", "onlyWhenUnfocused", true);
                        h.config_mut().set_value("autoJumpToMessage", "onlyWhenUnfocused", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "autoZipper" {
                let exts = phoenix_darkcord::host().read().config().get_str("autoZipper", "extensions", ".psd,.blend,.exe,.dmg,.app,.apk,.iso");
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center()
                    .child(div().text_xs().text_color(text_muted).child(format!("extensions: {exts}")));
                panel = panel.child(row);
            } else if sel_id == "bannersEverywhere" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("animate", false),
                    ("preferNameplate", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("bannersEverywhere", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-be-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("bannersEverywhere", k, def);
                            h.config_mut().set_value("bannersEverywhere", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "baseDecoder" {
                let cm = phoenix_darkcord::host().read().config().get_str("baseDecoder", "clickMethod", "Left");
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center().child(
                    compact_btn("dc-cfg-bdec-cm", format!("clickMethod: {cm}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("baseDecoder", "clickMethod", "Left");
                            let next = if cur == "Left" { "Right" } else { "Left" };
                            h.config_mut().set_value("baseDecoder", "clickMethod", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "betterActivities" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let isz = phoenix_darkcord::host().read().config().get_usize("betterActivities", "iconSize", 15);
                let sty = phoenix_darkcord::host().read().config().get_str("betterActivities", "allActivitiesStyle", "carousel");
                row = row
                    .child(
                        compact_btn("dc-cfg-bact-isz", format!("iconSize: {isz}px"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_usize("betterActivities", "iconSize", 15);
                                let next = match cur { 10 => 15, 15 => 20, _ => 10 };
                                h.config_mut().set_value("betterActivities", "iconSize", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn("dc-cfg-bact-sty", format!("allActivitiesStyle: {sty}"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_str("betterActivities", "allActivitiesStyle", "carousel");
                                let next = if cur == "carousel" { "list" } else { "carousel" };
                                h.config_mut().set_value("betterActivities", "allActivitiesStyle", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    );
                for (k, def) in [
                    ("memberList", true),
                    ("specialFirst", true),
                    ("renderGifs", true),
                    ("removeGameActivityStatus", false),
                    ("userPopout", true),
                    ("hideTooltip", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("betterActivities", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-bact-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("betterActivities", k, def);
                            h.config_mut().set_value("betterActivities", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "betterAudioPlayer.desktop" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("oscilloscope", true),
                    ("spectrograph", true),
                    ("oscilloscopeSolidColor", false),
                    ("spectrographSolidColor", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("betterAudioPlayer.desktop", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-bap-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("betterAudioPlayer.desktop", k, def);
                            h.config_mut().set_value("betterAudioPlayer.desktop", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let oc = phoenix_darkcord::host().read().config().get_str("betterAudioPlayer.desktop", "oscilloscopeColor", "255, 255, 255");
                let sc = phoenix_darkcord::host().read().config().get_str("betterAudioPlayer.desktop", "spectrographColor", "33, 150, 243");
                row = row.child(div().text_xs().text_color(text_muted).child(format!("oscilloscopeColor: {oc} | spectrographColor: {sc}")));
                panel = panel.child(row);
            } else if sel_id == "betterBackreading" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let mode = phoenix_darkcord::host().read().config().get_str("betterBackreading", "channelOpenScrollMode", "saved");
                let ism = phoenix_darkcord::host().read().config().get_str("betterBackreading", "imageScrollMargin", "1500");
                let mlb = phoenix_darkcord::host().read().config().get_str("betterBackreading", "messageLoadBuffer", "1500");
                let mc = phoenix_darkcord::host().read().config().get_str("betterBackreading", "messageCount", "50");
                let age = phoenix_darkcord::host().read().config().get_str("betterBackreading", "maximumLastReadAge", "10080");
                row = row.child(
                    compact_btn("dc-cfg-bbr-mode", format!("channelOpenScrollMode: {mode}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("betterBackreading", "channelOpenScrollMode", "saved");
                            let next = match cur.as_str() {
                                "savedLatest" => "saved",
                                "saved" => "unread",
                                "unread" => "bottom",
                                "bottom" => "default",
                                _ => "savedLatest",
                            };
                            h.config_mut().set_value("betterBackreading", "channelOpenScrollMode", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                for (k, def) in [
                    ("useDiscordMessageCount", true),
                    ("showJumpToPresentSooner", true),
                    ("addChatbarButton", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("betterBackreading", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-bbr-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("betterBackreading", k, def);
                            h.config_mut().set_value("betterBackreading", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                row = row
                    .child(
                        compact_btn("dc-cfg-bbr-clear", "Clear Saved History", BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                h.config_mut().set_value("betterBackreading", "savedHistory", serde_json::json!({}));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(div().text_xs().text_color(text_muted).child(format!(
                        "imageScrollMargin: {ism}px | messageLoadBuffer: {mlb}px | messageCount: {mc} | maxAge: {age}m"
                    )));
                panel = panel.child(row);
            } else if sel_id == "betterBanReasons" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let tid = phoenix_darkcord::host().read().config().get_bool("betterBanReasons", "isTextInputDefault", false);
                let r_count = phoenix_darkcord::host().read().config().get_value("betterBanReasons", "reasons").and_then(|v| v.as_array().map(|a| a.len())).unwrap_or(0);
                row = row
                    .child(
                        compact_btn(
                            "dc-cfg-bbrsn-tid",
                            format!("isTextInputDefault: {}", if tid { "ON" } else { "OFF" }),
                            if tid { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("betterBanReasons", "isTextInputDefault", false);
                            h.config_mut().set_value("betterBanReasons", "isTextInputDefault", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    )
                    .child(div().text_xs().text_color(text_muted).child(format!("reasons: {r_count}")))
                    .child(
                        compact_btn("dc-cfg-bbrsn-clear", "Clear reasons", BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                h.config_mut().set_value("betterBanReasons", "reasons", serde_json::json!([]));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    );
                panel = panel.child(row);
            } else if sel_id == "betterCommands" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("autoFillArguments", true),
                    ("allowNewlinesInCommands", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("betterCommands", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-bcmd-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("betterCommands", k, def);
                            h.config_mut().set_value("betterCommands", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "betterFolders" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let sfi = phoenix_darkcord::host().read().config().get_usize("betterFolders", "showFolderIcon", 1);
                let sfi_label = match sfi { 0 => "Never", 1 => "Always", _ => "MoreThanOne" };
                row = row.child(
                    compact_btn("dc-cfg-bf-sfi", format!("showFolderIcon: {sfi_label}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("betterFolders", "showFolderIcon", 1);
                            let next = (cur + 1) % 3;
                            h.config_mut().set_value("betterFolders", "showFolderIcon", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                for (k, def) in [
                    ("sidebar", true),
                    ("sidebarAnim", true),
                    ("closeAllFolders", false),
                    ("closeAllHomeButton", false),
                    ("closeOthers", false),
                    ("closeServerFolder", false),
                    ("forceOpen", false),
                    ("enableNestedFolders", true),
                    ("keepIcons", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("betterFolders", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-bf-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("betterFolders", k, def);
                            h.config_mut().set_value("betterFolders", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "betterForwards" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let fp = phoenix_darkcord::host().read().config().get_str("betterForwards", "forwardPreface", ">");
                row = row.child(
                    compact_btn("dc-cfg-bfwd-fp", format!("forwardPreface: {fp}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("betterForwards", "forwardPreface", ">");
                            let next = if cur == ">" { "-#" } else { ">" };
                            h.config_mut().set_value("betterForwards", "forwardPreface", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                for (k, def) in [
                    ("resendOnFail", true),
                    ("dontFollowForwards", false),
                    ("selfForward", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("betterForwards", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-bfwd-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("betterForwards", k, def);
                            h.config_mut().set_value("betterForwards", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "betterGifPicker" {
                let on = phoenix_darkcord::host().read().config().get_bool("betterGifPicker", "keepOpen", false);
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center().child(
                    compact_btn(
                        "dc-cfg-bgif-ko",
                        format!("keepOpen: {}", if on { "ON" } else { "OFF" }),
                        if on { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("betterGifPicker", "keepOpen", false);
                        h.config_mut().set_value("betterGifPicker", "keepOpen", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "betterImageEditor" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let ls = phoenix_darkcord::host().read().config().get_usize("betterImageEditor", "librarySize", 24);
                row = row.child(
                    compact_btn("dc-cfg-bie-ls", format!("librarySize: {ls}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("betterImageEditor", "librarySize", 24);
                            let next = match cur { 6 => 12, 12 => 24, 24 => 48, 48 => 100, _ => 6 };
                            h.config_mut().set_value("betterImageEditor", "librarySize", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                for (k, def) in [
                    ("rememberCrop", true),
                    ("saveCropped", true),
                    ("askBeforeSavingCropped", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("betterImageEditor", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-bie-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("betterImageEditor", k, def);
                            h.config_mut().set_value("betterImageEditor", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                row = row
                    .child(
                        compact_btn("dc-cfg-bie-forget", "Forget remembered framing", BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                h.config_mut().set_value("betterImageEditor", "crops", serde_json::json!({}));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn("dc-cfg-bie-transfer", "Open Library Folder (transfer)", BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, _cx| {
                                let dir = phoenix_darkcord::darkcord_data_dir();
                                let _ = phoenix_darkcord::open_folder_in_os(&dir);
                            })),
                    )
                    .child(
                        compact_btn("dc-cfg-bie-clear", "Clear saved pictures", BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                h.config_mut().set_value("betterImageEditor", "library", serde_json::json!([]));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    );
                panel = panel.child(row);
            } else if sel_id == "betterRoleContext" {
                let fmt = phoenix_darkcord::host().read().config().get_str("betterRoleContext", "roleIconFileFormat", "png");
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center().child(
                    compact_btn("dc-cfg-brc-fmt", format!("roleIconFileFormat: {fmt}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("betterRoleContext", "roleIconFileFormat", "png");
                            let next = match cur.as_str() { "png" => "webp", "webp" => "jpg", _ => "png" };
                            h.config_mut().set_value("betterRoleContext", "roleIconFileFormat", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "betterRoleDot" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("bothStyles", false),
                    ("copyRoleColorInProfilePopout", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("betterRoleDot", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-brd-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("betterRoleDot", k, def);
                            h.config_mut().set_value("betterRoleDot", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "betterSessions" {
                let bc = phoenix_darkcord::host().read().config().get_bool("betterSessions", "backgroundCheck", false);
                let ci = phoenix_darkcord::host().read().config().get_usize("betterSessions", "checkInterval", 20);
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center()
                    .child(
                        compact_btn(
                            "dc-cfg-bs-bc",
                            format!("backgroundCheck: {}", if bc { "ON" } else { "OFF" }),
                            if bc { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("betterSessions", "backgroundCheck", false);
                            h.config_mut().set_value("betterSessions", "backgroundCheck", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    )
                    .child(
                        compact_btn("dc-cfg-bs-ci", format!("checkInterval: {ci}m"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_usize("betterSessions", "checkInterval", 20);
                                let next = match cur { 5 => 10, 10 => 20, 20 => 30, 30 => 60, _ => 5 };
                                h.config_mut().set_value("betterSessions", "checkInterval", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    );
                panel = panel.child(row);
            } else if sel_id == "betterSettings" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("disableFade", true),
                    ("organizeMenu", true),
                    ("eagerLoad", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("betterSettings", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-bset-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("betterSettings", k, def);
                            h.config_mut().set_value("betterSettings", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "betterYoutubeEmbeds.desktop" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("fixBlockedEmbeds", true),
                    ("blockAds", true),
                    ("youtubeDescription", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("betterYoutubeEmbeds.desktop", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-byt-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("betterYoutubeEmbeds.desktop", k, def);
                            h.config_mut().set_value("betterYoutubeEmbeds.desktop", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "blockKeywords" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("useRegex", false),
                    ("caseSensitive", false),
                    ("ignoreBlockedMessages", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("blockKeywords", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-bkw-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("blockKeywords", k, def);
                            h.config_mut().set_value("blockKeywords", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let bw_count = phoenix_darkcord::host().read().config().get_str("blockKeywords", "blockedWords", "").split(',').filter(|s| !s.trim().is_empty()).count();
                row = row.child(div().text_xs().text_color(text_muted).child(format!("blockedWords: {bw_count} | regexHelper: active")));
                panel = panel.child(row);
            } else if sel_id == "blurNsfw" {
                let ba = phoenix_darkcord::host().read().config().get_usize("blurNsfw", "blurAmount", 10);
                let all = phoenix_darkcord::host().read().config().get_bool("blurNsfw", "blurAllChannels", false);
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center()
                    .child(
                        compact_btn("dc-cfg-bnsfw-ba", format!("blurAmount: {ba}px"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_usize("blurNsfw", "blurAmount", 10);
                                let next = match cur { 5 => 10, 10 => 20, 20 => 35, 35 => 50, _ => 5 };
                                h.config_mut().set_value("blurNsfw", "blurAmount", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn(
                            "dc-cfg-bnsfw-all",
                            format!("blurAllChannels: {}", if all { "ON" } else { "OFF" }),
                            if all { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("blurNsfw", "blurAllChannels", false);
                            h.config_mut().set_value("blurNsfw", "blurAllChannels", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                panel = panel.child(row);
            } else if sel_id == "bypassStatus" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let st = phoenix_darkcord::host().read().config().get_str("bypassStatus", "statusToUse", "dnd");
                row = row.child(
                    compact_btn("dc-cfg-bpst-st", format!("statusToUse: {st}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("bypassStatus", "statusToUse", "dnd");
                            let next = match cur.as_str() { "online" => "idle", "idle" => "dnd", "dnd" => "invisible", _ => "online" };
                            h.config_mut().set_value("bypassStatus", "statusToUse", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                for (k, def) in [
                    ("allowOutsideOfDms", false),
                    ("notificationSound", true),
                    ("respectSilentPings", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("bypassStatus", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-bpst-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("bypassStatus", k, def);
                            h.config_mut().set_value("bypassStatus", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let gc = phoenix_darkcord::host().read().config().get_str("bypassStatus", "guilds", "").split(',').filter(|s| !s.trim().is_empty()).count();
                let cc = phoenix_darkcord::host().read().config().get_str("bypassStatus", "channels", "").split(',').filter(|s| !s.trim().is_empty()).count();
                let uc = phoenix_darkcord::host().read().config().get_str("bypassStatus", "users", "").split(',').filter(|s| !s.trim().is_empty()).count();
                row = row.child(div().text_xs().text_color(text_muted).child(format!("guilds: {gc} | channels: {cc} | users: {uc}")));
                panel = panel.child(row);
            } else if sel_id == "channelBadges" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("oneBadgePerChannel", false),
                    ("showTextBadge", true),
                    ("showVoiceBadge", true),
                    ("showCategoryBadge", true),
                    ("showDirectoryBadge", true),
                    ("showAnnouncementThreadBadge", true),
                    ("showPublicThreadBadge", true),
                    ("showPrivateThreadBadge", true),
                    ("showStageBadge", true),
                    ("showAnnouncementBadge", true),
                    ("showForumBadge", true),
                    ("showMediaBadge", true),
                    ("showNSFWBadge", true),
                    ("showLockedBadge", true),
                    ("showRulesBadge", true),
                    ("showUnknownBadge", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("channelBadges", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-chb-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("channelBadges", k, def);
                            h.config_mut().set_value("channelBadges", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                row = row.child(div().text_xs().text_color(text_muted).child("15 custom badge labels & 15 badge colors configurable in darkcord-plugins.json"));
                panel = panel.child(row);
            } else if sel_id == "characterCounter" {
                let on = phoenix_darkcord::host().read().config().get_bool("characterCounter", "colorEffects", true);
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center().child(
                    compact_btn(
                        "dc-cfg-cc-ce",
                        format!("colorEffects: {}", if on { "ON" } else { "OFF" }),
                        if on { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("characterCounter", "colorEffects", true);
                        h.config_mut().set_value("characterCounter", "colorEffects", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "clientSideBlock" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let brd = phoenix_darkcord::host().read().config().get_str("clientSideBlock", "blockedReplyDisplay", "displayText");
                row = row.child(
                    compact_btn("dc-cfg-csb-brd", format!("blockedReplyDisplay: {brd}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("clientSideBlock", "blockedReplyDisplay", "displayText");
                            let next = if cur == "displayText" { "hideReply" } else { "displayText" };
                            h.config_mut().set_value("clientSideBlock", "blockedReplyDisplay", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                for (k, def) in [
                    ("hideVc", false),
                    ("hideBlockedUsers", true),
                    ("hideBlockedMessages", true),
                    ("hideEmptyRoles", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("clientSideBlock", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-csb-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("clientSideBlock", k, def);
                            h.config_mut().set_value("clientSideBlock", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let ub_c = phoenix_darkcord::host().read().config().get_str("clientSideBlock", "usersToBlock", "").split(',').filter(|s| !s.trim().is_empty()).count();
                let gb_c = phoenix_darkcord::host().read().config().get_str("clientSideBlock", "guildBlackList", "").split(',').filter(|s| !s.trim().is_empty()).count();
                let gw_c = phoenix_darkcord::host().read().config().get_str("clientSideBlock", "guildWhiteList", "").split(',').filter(|s| !s.trim().is_empty()).count();
                row = row.child(div().text_xs().text_color(text_muted).child(format!("usersToBlock: {ub_c} | guildBlackList: {gb_c} | guildWhiteList: {gw_c}")));
                panel = panel.child(row);
            } else if sel_id == "clientTheme" {
                let col = phoenix_darkcord::host().read().config().get_str("clientTheme", "color", "313338");
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center()
                    .child(div().text_xs().text_color(text_muted).child(format!("color: #{col}")))
                    .child(
                        compact_btn("dc-cfg-cth-reset", "Reset Color (#313338)", BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                h.config_mut().set_value("clientTheme", "color", serde_json::json!("313338"));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    );
                panel = panel.child(row);
            } else if sel_id == "clipsEnhancements.discordDesktop" {
                let rpt = phoenix_darkcord::host().read().config().get_str("clipsEnhancements.discordDesktop", "richPresenceTagging", "whenMatched");
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center()
                    .child(
                        compact_btn("dc-cfg-clip-rpt", format!("richPresenceTagging: {rpt}"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_str("clipsEnhancements.discordDesktop", "richPresenceTagging", "whenMatched");
                                let next = match cur.as_str() { "always" => "whenMatched", "whenMatched" => "never", _ => "always" };
                                h.config_mut().set_value("clipsEnhancements.discordDesktop", "richPresenceTagging", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(div().text_xs().text_color(text_muted).child("clipsLink: open Discord Clips settings for FPS/duration"));
                panel = panel.child(row);
            } else if sel_id == "commandPalette" {
                let cae = phoenix_darkcord::host().read().config().get_bool("commandPalette", "closeAfterExecute", true);
                let hk = phoenix_darkcord::host().read().config().get_str("commandPalette", "hotkey", "Ctrl+Shift+P");
                let cc_count = phoenix_darkcord::host().read().config().get_value("commandPalette", "customCommands").and_then(|v| v.as_array().map(|a| a.len())).unwrap_or(0);
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center()
                    .child(
                        compact_btn(
                            "dc-cfg-cpal-cae",
                            format!("closeAfterExecute: {}", if cae { "ON" } else { "OFF" }),
                            if cae { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("commandPalette", "closeAfterExecute", true);
                            h.config_mut().set_value("commandPalette", "closeAfterExecute", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    )
                    .child(div().text_xs().text_color(text_muted).child(format!("hotkey: {hk} | customCommands: {cc_count}")));
                panel = panel.child(row);
            } else if sel_id == "consoleJanitor" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("disableLoggers", false),
                    ("disableSpotifyLogger", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("consoleJanitor", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-cj-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("consoleJanitor", k, def);
                            h.config_mut().set_value("consoleJanitor", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let wl = phoenix_darkcord::host().read().config().get_str("consoleJanitor", "whitelistedLoggers", "GatewaySocket; Routing/Utils");
                row = row.child(div().text_xs().text_color(text_muted).child(format!("whitelistedLoggers: {wl} | allowLevel: error")));
                panel = panel.child(row);
            } else if sel_id == "contentWarning" {
                let oc = phoenix_darkcord::host().read().config().get_bool("contentWarning", "onClick", false);
                let fc = phoenix_darkcord::host().read().config().get_value("contentWarning", "flagged").and_then(|v| v.as_array().map(|a| a.len())).unwrap_or(0);
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center()
                    .child(
                        compact_btn(
                            "dc-cfg-cw-oc",
                            format!("onClick: {}", if oc { "ON" } else { "OFF" }),
                            if oc { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("contentWarning", "onClick", false);
                            h.config_mut().set_value("contentWarning", "onClick", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    )
                    .child(div().text_xs().text_color(text_muted).child(format!("flagged words: {fc}")))
                    .child(
                        compact_btn("dc-cfg-cw-clear", "Clear flagged", BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                h.config_mut().set_value("contentWarning", "flagged", serde_json::json!([]));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    );
                panel = panel.child(row);
            } else if sel_id == "copyEmojiMarkdown" {
                let on = phoenix_darkcord::host().read().config().get_bool("copyEmojiMarkdown", "copyUnicode", true);
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center().child(
                    compact_btn(
                        "dc-cfg-cem-cu",
                        format!("copyUnicode: {}", if on { "ON" } else { "OFF" }),
                        if on { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("copyEmojiMarkdown", "copyUnicode", true);
                        h.config_mut().set_value("copyEmojiMarkdown", "copyUnicode", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "cursorBuddy" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let bud = phoenix_darkcord::host().read().config().get_str("cursorBuddy", "buddy", "oneko");
                let spd = phoenix_darkcord::host().read().config().get_usize("cursorBuddy", "speed", 10);
                let fps = phoenix_darkcord::host().read().config().get_usize("cursorBuddy", "fps", 24);
                let sz = phoenix_darkcord::host().read().config().get_usize("cursorBuddy", "size", 120);
                let fc = phoenix_darkcord::host().read().config().get_str("cursorBuddy", "furColor", "#FFFFFF");
                let oc = phoenix_darkcord::host().read().config().get_str("cursorBuddy", "outlineColor", "#000000");
                row = row
                    .child(
                        compact_btn("dc-cfg-cb-bud", format!("buddy: {bud}"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_str("cursorBuddy", "buddy", "oneko");
                                let next = if cur == "oneko" { "fathorse" } else { "oneko" };
                                h.config_mut().set_value("cursorBuddy", "buddy", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn("dc-cfg-cb-spd", format!("speed: {spd}"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_usize("cursorBuddy", "speed", 10);
                                let next = match cur { 5 => 10, 10 => 15, 15 => 25, _ => 5 };
                                h.config_mut().set_value("cursorBuddy", "speed", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn("dc-cfg-cb-fps", format!("fps: {fps}"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_usize("cursorBuddy", "fps", 24);
                                let next = match cur { 12 => 24, 24 => 30, 30 => 60, _ => 12 };
                                h.config_mut().set_value("cursorBuddy", "fps", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn("dc-cfg-cb-sz", format!("size: {sz}"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_usize("cursorBuddy", "size", 120);
                                let next = match cur { 80 => 120, 120 => 160, 160 => 220, _ => 80 };
                                h.config_mut().set_value("cursorBuddy", "size", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    );
                for (k, def) in [
                    ("fade", true),
                    ("freeroam", true),
                    ("shake", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("cursorBuddy", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-cb-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("cursorBuddy", k, def);
                            h.config_mut().set_value("cursorBuddy", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                row = row.child(div().text_xs().text_color(text_muted).child(format!("furColor: {fc} | outlineColor: {oc}")));
                panel = panel.child(row);
            } else if sel_id == "customCommands" {
                let tc = phoenix_darkcord::host().read().config().get_value("customCommands", "tagsList").and_then(|v| v.as_object().map(|m| m.len())).unwrap_or(0);
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center()
                    .child(div().text_xs().text_color(text_muted).child(format!("tagsList: {tc} custom commands")))
                    .child(
                        compact_btn("dc-cfg-ccmd-clear", "Clear tagsList", BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                h.config_mut().set_value("customCommands", "tagsList", serde_json::json!({}));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    );
                panel = panel.child(row);
            } else if sel_id == "customFolderIcons" {
                let si = phoenix_darkcord::host().read().config().get_bool("customFolderIcons", "solidIcon", false);
                let fi_c = phoenix_darkcord::host().read().config().get_value("customFolderIcons", "folderIcons").and_then(|v| v.as_object().map(|m| m.len())).unwrap_or(0);
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center()
                    .child(
                        compact_btn(
                            "dc-cfg-cfi-si",
                            format!("solidIcon: {}", if si { "ON" } else { "OFF" }),
                            if si { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("customFolderIcons", "solidIcon", false);
                            h.config_mut().set_value("customFolderIcons", "solidIcon", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    )
                    .child(div().text_xs().text_color(text_muted).child(format!("folderIcons: {fi_c}")));
                panel = panel.child(row);
            } else if sel_id == "customIdle" {
                let it = phoenix_darkcord::host().read().config().get_usize("customIdle", "idleTimeout", 10);
                let ri = phoenix_darkcord::host().read().config().get_bool("customIdle", "remainInIdle", true);
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center()
                    .child(
                        compact_btn("dc-cfg-ci-it", format!("idleTimeout: {it}m"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_usize("customIdle", "idleTimeout", 10);
                                let next = match cur { 0 => 5, 5 => 10, 10 => 15, 15 => 30, 30 => 60, _ => 0 };
                                h.config_mut().set_value("customIdle", "idleTimeout", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn(
                            "dc-cfg-ci-ri",
                            format!("remainInIdle: {}", if ri { "ON" } else { "OFF" }),
                            if ri { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("customIdle", "remainInIdle", true);
                            h.config_mut().set_value("customIdle", "remainInIdle", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                panel = panel.child(row);
            } else if sel_id == "customRPC" {
                let app_id = phoenix_darkcord::host().read().config().get_str("customRPC", "appID", "");
                let details = phoenix_darkcord::host().read().config().get_str("customRPC", "details", "");
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center()
                    .child(div().text_xs().text_color(text_muted).child(format!(
                        "appID: {} | details: {}",
                        if app_id.is_empty() { "unset" } else { app_id.as_str() },
                        if details.is_empty() { "unset" } else { details.as_str() },
                    )))
                    .child(
                        compact_btn("dc-cfg-crpc-dir", "Open Config Folder", BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, _cx| {
                                let dir = phoenix_darkcord::darkcord_data_dir();
                                let _ = phoenix_darkcord::open_folder_in_os(&dir);
                            })),
                    );
                panel = panel.child(row);
            } else if sel_id == "customSounds" {
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center()
                    .child(div().text_xs().text_color(text_muted).child("overrides: manage custom sound files & volumes"))
                    .child(
                        compact_btn("dc-cfg-csnd-dir", "Open Config Folder", BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, _cx| {
                                let dir = phoenix_darkcord::darkcord_data_dir();
                                let _ = phoenix_darkcord::open_folder_in_os(&dir);
                            })),
                    )
                    .child(
                        compact_btn("dc-cfg-csnd-reset", "Reset Overrides", BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                h.config_mut().set_value("customSounds", "overrides", serde_json::json!({}));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    );
                panel = panel.child(row);
            } else if sel_id == "customStatusTimeouts" {
                let sft = phoenix_darkcord::host().read().config().get_bool("customStatusTimeouts", "showForeverOnTop", true);
                let es = phoenix_darkcord::host().read().config().get_str("customStatusTimeouts", "extraSeconds", "15, 30, 45");
                let em = phoenix_darkcord::host().read().config().get_str("customStatusTimeouts", "extraMinutes", "5, 10, 30");
                let eh = phoenix_darkcord::host().read().config().get_str("customStatusTimeouts", "extraHours", "2, 4, 6, 12");
                let ed = phoenix_darkcord::host().read().config().get_str("customStatusTimeouts", "extraDays", "1, 2");
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center()
                    .child(
                        compact_btn(
                            "dc-cfg-cst-sft",
                            format!("showForeverOnTop: {}", if sft { "ON" } else { "OFF" }),
                            if sft { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("customStatusTimeouts", "showForeverOnTop", true);
                            h.config_mut().set_value("customStatusTimeouts", "showForeverOnTop", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    )
                    .child(div().text_xs().text_color(text_muted).child(format!(
                        "s: [{es}] | m: [{em}] | h: [{eh}] | d: [{ed}]"
                    )));
                panel = panel.child(row);
            } else if sel_id == "customTimestamps" {
                let fc = phoenix_darkcord::host().read().config().get_value("customTimestamps", "formats").and_then(|v| v.as_object().map(|m| m.len())).unwrap_or(0);
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center()
                    .child(div().text_xs().text_color(text_muted).child(format!("formats: {fc} custom overrides")))
                    .child(
                        compact_btn("dc-cfg-cts-reset", "Reset Formats", BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                h.config_mut().set_value("customTimestamps", "formats", serde_json::json!({}));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    );
                panel = panel.child(row);
            } else if sel_id == "customUserColors" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("dmList", true),
                    ("colorInServers", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("customUserColors", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-cuc-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("customUserColors", k, def);
                            h.config_mut().set_value("customUserColors", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "dearrow" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let re_idx = phoenix_darkcord::host().read().config().get_usize("dearrow", "replaceElements", 0);
                let re_label = match re_idx { 1 => "Titles", 2 => "Thumbnails", _ => "All" };
                row = row.child(
                    compact_btn("dc-cfg-da-re", format!("replaceElements: {re_label}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("dearrow", "replaceElements", 0);
                            let next = (cur + 1) % 3;
                            h.config_mut().set_value("dearrow", "replaceElements", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                for (k, def) in [
                    ("hideButton", false),
                    ("dearrowByDefault", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("dearrow", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-da-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("dearrow", k, def);
                            h.config_mut().set_value("dearrow", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "declutter" {
                panel = panel.child(div().text_xs().text_color(text_primary).child("User Profile"));
                let mut r_prof = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("removeAvatarDecoration", false),
                    ("removeNameplate", true),
                    ("removeProfileEffect", true),
                    ("removeClanTag", true),
                    ("alwaysShowUsername", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("declutter", k, def);
                    r_prof = r_prof.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-dcl-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("declutter", k, def);
                            h.config_mut().set_value("declutter", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(r_prof);
                panel = panel.child(div().text_xs().text_color(text_primary).child("Above Friends/DMs List & Misc"));
                let mut r_misc = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("removeShopAboveDms", false),
                    ("removeQuestsAboveDms", false),
                    ("removeServerBoostInfo", true),
                    ("removeBillingSettings", true),
                    ("removeGiftButton", true),
                    ("removeUnavailableEmojiPicker", true),
                    ("removeAudioMenus", true),
                    ("removeButtonTooltips", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("declutter", k, def);
                    r_misc = r_misc.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-dcl-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("declutter", k, def);
                            h.config_mut().set_value("declutter", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(r_misc);
            } else if sel_id == "decor" {
                let ag = phoenix_darkcord::host().read().config().get_bool("decor", "agreedToGuidelines", false);
                let url = phoenix_darkcord::host().read().config().get_str("decor", "baseUrl", "https://decor.fieryflames.dev");
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center()
                    .child(
                        compact_btn(
                            "dc-cfg-dec-ag",
                            format!("agreedToGuidelines: {}", if ag { "ON" } else { "OFF" }),
                            if ag { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("decor", "agreedToGuidelines", false);
                            h.config_mut().set_value("decor", "agreedToGuidelines", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    )
                    .child(div().text_xs().text_color(text_muted).child(format!("baseUrl: {url}")));
                panel = panel.child(row);
            } else if sel_id == "dragify" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let uo = phoenix_darkcord::host().read().config().get_str("dragify", "userOutput", "mention");
                let co = phoenix_darkcord::host().read().config().get_str("dragify", "channelOutput", "mention");
                let exp = phoenix_darkcord::host().read().config().get_usize("dragify", "inviteExpireAfter", 0);
                let mu = phoenix_darkcord::host().read().config().get_usize("dragify", "inviteMaxUses", 0);
                row = row
                    .child(
                        compact_btn("dc-cfg-drg-uo", format!("userOutput: {uo}"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_str("dragify", "userOutput", "mention");
                                let next = if cur == "mention" { "id" } else { "mention" };
                                h.config_mut().set_value("dragify", "userOutput", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn("dc-cfg-drg-co", format!("channelOutput: {co}"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_str("dragify", "channelOutput", "mention");
                                let next = if cur == "mention" { "link" } else { "mention" };
                                h.config_mut().set_value("dragify", "channelOutput", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn("dc-cfg-drg-exp", format!("inviteExpireAfter: {exp}s"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_usize("dragify", "inviteExpireAfter", 0);
                                let next = match cur {
                                    0 => 1800, 1800 => 3600, 3600 => 21600,
                                    21600 => 43200, 43200 => 86400, 86400 => 604800, _ => 0,
                                };
                                h.config_mut().set_value("dragify", "inviteExpireAfter", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn("dc-cfg-drg-mu", format!("inviteMaxUses: {mu}"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_usize("dragify", "inviteMaxUses", 0);
                                let next = match cur { 0 => 1, 1 => 5, 5 => 10, 10 => 25, 25 => 50, 50 => 100, _ => 0 };
                                h.config_mut().set_value("dragify", "inviteMaxUses", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    );
                for (k, def) in [
                    ("inviteTemporaryMembership", false),
                    ("reuseExistingInvites", false),
                    ("allowChatBodyDrop", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("dragify", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-drg-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("dragify", k, def);
                            h.config_mut().set_value("dragify", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "editUsers" {
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center()
                    .child(div().text_xs().text_color(text_muted).child("editUsers: right-click any user to edit local display name/avatar overrides"))
                    .child(
                        compact_btn("dc-cfg-eu-dir", "Open Config Folder", BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, _cx| {
                                let dir = phoenix_darkcord::darkcord_data_dir();
                                let _ = phoenix_darkcord::open_folder_in_os(&dir);
                            })),
                    );
                panel = panel.child(row);
            } else if sel_id == "equiTweaks" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("noMirroredCamera", false),
                    ("removeActivitySection", false),
                    ("showYourOwnActivityButtons", false),
                    ("refreshSlashCommands", false),
                    ("forceRoleIcon", false),
                    ("accountStandingButton", false),
                    ("restoreFileDownloadButton", false),
                    ("noBulletPoints", false),
                    ("noModalAnimation", false),
                    ("disableAdoptTagPrompt", false),
                    ("disableHolidayNotifications", false),
                    ("jsonGateway", false),
                    ("hideVoiceIndicatorForMutedChannels", false),
                    ("noOnboarding", false),
                    ("removeChannelSuggestions", false),
                    ("showAllBadges", false),
                    ("gifPickerTyping", false),
                    ("enableAutoCorrect", false),
                    ("autoCorrect", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("equiTweaks", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-eqt-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("equiTweaks", k, def);
                            h.config_mut().set_value("equiTweaks", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "equissant" {
                let amt = phoenix_darkcord::host().read().config().get_usize("equissant", "amount", 10);
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center().child(
                    compact_btn("dc-cfg-eqs-amt", format!("amount: {amt}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("equissant", "amount", 10);
                            let next = match cur { 3 => 5, 5 => 10, 10 => 20, _ => 3 };
                            h.config_mut().set_value("equissant", "amount", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "exitSounds" {
                let gid = phoenix_darkcord::host().read().config().get_str("exitSounds", "soundGuildId", "");
                let sid = phoenix_darkcord::host().read().config().get_str("exitSounds", "soundId", "");
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center()
                    .child(div().text_xs().text_color(text_muted).child(format!(
                        "soundGuildId: {} | soundId: {}",
                        if gid.is_empty() { "unset" } else { gid.as_str() },
                        if sid.is_empty() { "unset" } else { sid.as_str() },
                    )));
                panel = panel.child(row);
            } else if sel_id == "experiments" {
                let on = phoenix_darkcord::host().read().config().get_bool("experiments", "toolbarDevMenu", false);
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center().child(
                    compact_btn(
                        "dc-cfg-exp-tdm",
                        format!("toolbarDevMenu: {}", if on { "ON" } else { "OFF" }),
                        if on { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("experiments", "toolbarDevMenu", false);
                        h.config_mut().set_value("experiments", "toolbarDevMenu", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "exportMessages" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("openFileAfterExport", true),
                    ("exportContacts", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("exportMessages", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-expm-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("exportMessages", k, def);
                            h.config_mut().set_value("exportMessages", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                row = row.child(
                    compact_btn("dc-cfg-expm-dir", "Open Exports Folder", BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, _cx| {
                            let dir = phoenix_darkcord::darkcord_data_dir();
                            let _ = phoenix_darkcord::open_folder_in_os(&dir);
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "expressionManager" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("editAndDelete", true),
                    ("stickerCopyAndOpen", true),
                    ("recents", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("expressionManager", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-emgr-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("expressionManager", k, def);
                            h.config_mut().set_value("expressionManager", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "fakeProfileThemes" {
                let nf = phoenix_darkcord::host().read().config().get_bool("fakeProfileThemes", "nitroFirst", true);
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center().child(
                    compact_btn(
                        "dc-cfg-fpt-nf",
                        format!("nitroFirst: {}", if nf { "Nitro colors" } else { "Fake colors" }),
                        if nf { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("fakeProfileThemes", "nitroFirst", true);
                        h.config_mut().set_value("fakeProfileThemes", "nitroFirst", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "fastDeleteChannels" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let kb = phoenix_darkcord::host().read().config().get_str("fastDeleteChannels", "keyBind", "KeyZ");
                row = row.child(div().text_xs().text_color(text_muted).child(format!("keyBind: {kb}")));
                for (k, def) in [
                    ("reqCtrl", true),
                    ("reqShift", true),
                    ("reqAlt", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("fastDeleteChannels", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-fdc-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("fastDeleteChannels", k, def);
                            h.config_mut().set_value("fastDeleteChannels", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "favEmojiFirst" {
                let ac = phoenix_darkcord::host().read().config().get_value("favEmojiFirst", "aliases").and_then(|v| v.as_object().map(|m| m.len())).unwrap_or(0);
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center()
                    .child(div().text_xs().text_color(text_muted).child(format!("aliases: {ac}")))
                    .child(
                        compact_btn("dc-cfg-fef-clear", "Clear All Aliases", BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                h.config_mut().set_value("favEmojiFirst", "aliases", serde_json::json!({}));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    );
                panel = panel.child(row);
            } else if sel_id == "favGifSearch" {
                let so = phoenix_darkcord::host().read().config().get_str("favGifSearch", "searchOption", "hostandpath");
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center().child(
                    compact_btn("dc-cfg-fgs-so", format!("searchOption: {so}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("favGifSearch", "searchOption", "hostandpath");
                            let next = match cur.as_str() { "url" => "path", "path" => "hostandpath", _ => "url" };
                            h.config_mut().set_value("favGifSearch", "searchOption", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "fileUpload" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let svc = phoenix_darkcord::host().read().config().get_str("fileUpload", "serviceType", "catbox");
                let le = phoenix_darkcord::host().read().config().get_str("fileUpload", "litterboxExpiry", "24h");
                let to = phoenix_darkcord::host().read().config().get_usize("fileUpload", "uploadTimeoutMs", 300000);
                row = row
                    .child(
                        compact_btn("dc-cfg-fu-svc", format!("serviceType: {svc}"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_str("fileUpload", "serviceType", "catbox");
                                let next = match cur.as_str() {
                                    "catbox" => "litterbox",
                                    "litterbox" => "gofile",
                                    "gofile" => "zipline",
                                    "zipline" => "s3",
                                    _ => "catbox",
                                };
                                h.config_mut().set_value("fileUpload", "serviceType", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    )
                    .child(
                        compact_btn("dc-cfg-fu-le", format!("litterboxExpiry: {le}"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_str("fileUpload", "litterboxExpiry", "24h");
                                let next = match cur.as_str() { "1h" => "12h", "12h" => "24h", "24h" => "72h", _ => "1h" };
                                h.config_mut().set_value("fileUpload", "litterboxExpiry", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    );
                for (k, def) in [
                    ("s3ForcePathStyle", true),
                    ("disableFallbacks", false),
                    ("autoSend", false),
                    ("autoFormat", false),
                    ("bypassDiscordUpload", true),
                    ("bypassDiscordUploadOnlyOverLimit", true),
                    ("stripQueryParams", false),
                    ("embedProxyEnabled", false),
                    ("apngToGif", false),
                    ("preserveOriginalFilename", true),
                    ("autoCopy", true),
                    ("autoUploadPastedFiles", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("fileUpload", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-fu-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("fileUpload", k, def);
                            h.config_mut().set_value("fileUpload", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                row = row.child(div().text_xs().text_color(text_muted).child(format!(
                    "uploadTimeoutMs: {to} | API keys, Zipline, S3, ShareX JSON configurable in darkcord-plugins.json"
                )));
                panel = panel.child(row);
            } else if sel_id == "findReply" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("includePings", false),
                    ("includeAuthor", false),
                    ("hideButtonIfNoReply", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("findReply", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-fr-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("findReply", k, def);
                            h.config_mut().set_value("findReply", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "fixImagesQuality" {
                let on = phoenix_darkcord::host().read().config().get_bool("fixImagesQuality", "originalImagesInChat", false);
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center().child(
                    compact_btn(
                        "dc-cfg-fiq-orig",
                        format!("originalImagesInChat: {}", if on { "ON" } else { "OFF" }),
                        if on { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("fixImagesQuality", "originalImagesInChat", false);
                        h.config_mut().set_value("fixImagesQuality", "originalImagesInChat", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "fixSpotifyEmbeds.desktop" {
                let vol = phoenix_darkcord::host().read().config().get_usize("fixSpotifyEmbeds.desktop", "volume", 10);
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center().child(
                    compact_btn("dc-cfg-fse-vol", format!("volume: {vol}%"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("fixSpotifyEmbeds.desktop", "volume", 10);
                            let next = match cur { 0 => 10, 10 => 20, 20 => 40, 40 => 60, 60 => 80, 80 => 100, _ => 0 };
                            h.config_mut().set_value("fixSpotifyEmbeds.desktop", "volume", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "fontLoader" {
                let sf = phoenix_darkcord::host().read().config().get_str("fontLoader", "selectedFont", "");
                let cb = phoenix_darkcord::host().read().config().get_bool("fontLoader", "applyOnCodeBlocks", false);
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center()
                    .child(
                        compact_btn(
                            "dc-cfg-fl-cb",
                            format!("applyOnCodeBlocks: {}", if cb { "ON" } else { "OFF" }),
                            if cb { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("fontLoader", "applyOnCodeBlocks", false);
                            h.config_mut().set_value("fontLoader", "applyOnCodeBlocks", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    )
                    .child(div().text_xs().text_color(text_muted).child(format!(
                        "selectedFont: {}",
                        if sf.is_empty() { "default" } else { sf.as_str() }
                    )));
                panel = panel.child(row);
            } else if sel_id == "forwardAnywhere" {
                let fp = phoenix_darkcord::host().read().config().get_str("forwardAnywhere", "forwardPreface", ">");
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center().child(
                    compact_btn("dc-cfg-fa-fp", format!("forwardPreface: {fp}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("forwardAnywhere", "forwardPreface", ">");
                            let next = if cur == ">" { "-#" } else { ">" };
                            h.config_mut().set_value("forwardAnywhere", "forwardPreface", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "friendTags" {
                let tc = phoenix_darkcord::host().read().config().get_value("friendTags", "tagConfiguration").and_then(|v| v.as_array().map(|a| a.len())).unwrap_or(0);
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center()
                    .child(div().text_xs().text_color(text_muted).child(format!("tagConfiguration: {tc} tags")))
                    .child(
                        compact_btn("dc-cfg-ft-clear", "Clear Tags", BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                h.config_mut().set_value("friendTags", "tagConfiguration", serde_json::json!([]));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    );
                panel = panel.child(row);
            } else if sel_id == "gameActivityToggle" {
                let oi = phoenix_darkcord::host().read().config().get_bool("gameActivityToggle", "oldIcon", false);
                let loc = phoenix_darkcord::host().read().config().get_str("gameActivityToggle", "location", "PANEL");
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center()
                    .child(
                        compact_btn(
                            "dc-cfg-gat-oi",
                            format!("oldIcon: {}", if oi { "ON" } else { "OFF" }),
                            if oi { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("gameActivityToggle", "oldIcon", false);
                            h.config_mut().set_value("gameActivityToggle", "oldIcon", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    )
                    .child(
                        compact_btn("dc-cfg-gat-loc", format!("location: {loc}"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_str("gameActivityToggle", "location", "PANEL");
                                let next = if cur == "PANEL" { "TOOLBOX" } else { "PANEL" };
                                h.config_mut().set_value("gameActivityToggle", "location", serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    );
                panel = panel.child(row);
            } else if sel_id == "ghosted" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let mit = phoenix_darkcord::host().read().config().get_usize("ghosted", "maxInactiveTimeMs", 0) as u64;
                let mit_lbl = match mit {
                    3_600_000 => "1h",
                    86_400_000 => "1d",
                    604_800_000 => "1w",
                    2_592_000_000 => "1mo",
                    _ => "none",
                };
                row = row.child(
                    compact_btn("dc-cfg-gh-mit", format!("maxInactiveTimeMs: {mit_lbl}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("ghosted", "maxInactiveTimeMs", 0) as u64;
                            let next: u64 = match cur {
                                0 => 3_600_000,
                                3_600_000 => 86_400_000,
                                86_400_000 => 604_800_000,
                                604_800_000 => 2_592_000_000,
                                _ => 0,
                            };
                            h.config_mut().set_value("ghosted", "maxInactiveTimeMs", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                for (k, def) in [
                    ("showIndicator", true),
                    ("showDmIcons", true),
                    ("ignoreGroupDms", false),
                    ("ignoreBots", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("ghosted", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-gh-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("ghosted", k, def);
                            h.config_mut().set_value("ghosted", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let ec = phoenix_darkcord::host().read().config().get_str("ghosted", "exemptedChannels", "").split(',').filter(|s| !s.trim().is_empty()).count();
                row = row.child(div().text_xs().text_color(text_muted).child(format!("exemptedChannels: {ec}")));
                panel = panel.child(row);
            }

            if stored_entries.is_empty() {
                panel = panel.child(
                    div()
                        .text_xs()
                        .text_color(text_muted)
                        .child("No custom overrides saved yet. Edit darkcord-plugins.json or toggle options above."),
                );
            } else if sel_id == "channelTabs" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let startup = phoenix_darkcord::host().read().config().get_str("channelTabs", "onStartup", "nothing");
                row = row.child(
                    compact_btn("dc-cfg-ctabs-startup", format!("onStartup: {startup}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("channelTabs", "onStartup", "nothing");
                            let next = match cur.as_str() {
                                "nothing" => "remember",
                                "remember" => "preset",
                                _ => "nothing",
                            };
                            h.config_mut().set_value("channelTabs", "onStartup", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                for (k, def) in [
                    ("noPomeloNames", false),
                    ("showStatusIndicators", true),
                    ("showBookmarkBar", true),
                    ("bookmarkNotificationDot", true),
                    ("persistUnreadCountFallback", true),
                    ("widerTabsAndBookmarks", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("channelTabs", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-ctabs-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("channelTabs", k, def);
                            h.config_mut().set_value("channelTabs", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let tws = phoenix_darkcord::host().read().config().get_usize("channelTabs", "tabWidthScale", 100);
                row = row.child(
                    compact_btn("dc-cfg-ctabs-tws", format!("tabWidthScale: {tws}%"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("channelTabs", "tabWidthScale", 100);
                            let next = match cur {
                                80 => 100,
                                100 => 120,
                                120 => 150,
                                _ => 80,
                            };
                            h.config_mut().set_value("channelTabs", "tabWidthScale", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                row = row.child(
                    div().text_xs().text_color(text_muted)
                        .child("Tab sets & presets stored in Darkcord plugin config."),
                );
                panel = panel.child(row);
            } else if sel_id == "discordDevBanner" {
                let mut col = div().flex().flex_col().gap_1();
                let fmt = phoenix_darkcord::host().read().config().get_str(
                    "discordDevBanner",
                    "format",
                    "{buildChannel} {buildNumber} ({buildHash}) | {equicordName} {equicordVersion} ({equicordHash})",
                );
                col = col.child(
                    div().text_xs().text_color(text_muted)
                        .child(format!("format: {fmt}")),
                );
                col = col.child(
                    compact_btn("dc-cfg-ddb-reset", "Reset format to default", BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            h.config_mut().set_value(
                                "discordDevBanner",
                                "format",
                                serde_json::json!("{buildChannel} {buildNumber} ({buildHash}) | {equicordName} {equicordVersion} ({equicordHash})"),
                            );
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(col);
            } else if sel_id == "gifCollections" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("onlyShowCollections", false),
                    ("stopWarnings", false),
                    ("showCopyImageLink", false),
                    ("preventDuplicates", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("gifCollections", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-gcol-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("gifCollections", k, def);
                            h.config_mut().set_value("gifCollections", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let sort_order = phoenix_darkcord::host().read().config().get_str("gifCollections", "collectionsSortOrder", "asc");
                row = row.child(
                    compact_btn("dc-cfg-gcol-order", format!("sortOrder: {sort_order}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("gifCollections", "collectionsSortOrder", "asc");
                            let next = if cur == "asc" { "desc" } else { "asc" };
                            h.config_mut().set_value("gifCollections", "collectionsSortOrder", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let item_pfx = phoenix_darkcord::host().read().config().get_str("gifCollections", "itemPrefix", "gc-item:");
                let col_pfx = phoenix_darkcord::host().read().config().get_str("gifCollections", "collectionPrefix", "gc:");
                row = row.child(
                    div().text_xs().text_color(text_muted)
                        .child(format!("Prefixes: item={item_pfx} | collection={col_pfx}")),
                );
                panel = panel.child(row);
            } else if sel_id == "gifMaker" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let mw = phoenix_darkcord::host().read().config().get_usize("gifMaker", "maxWidth", 1024);
                let mh = phoenix_darkcord::host().read().config().get_usize("gifMaker", "maxHeight", 576);
                row = row.child(
                    compact_btn("dc-cfg-gm-mw", format!("maxWidth: {mw}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("gifMaker", "maxWidth", 1024);
                            let next = match cur {
                                512 => 768,
                                768 => 1024,
                                1024 => 1280,
                                _ => 512,
                            };
                            h.config_mut().set_value("gifMaker", "maxWidth", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                row = row.child(
                    compact_btn("dc-cfg-gm-mh", format!("maxHeight: {mh}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("gifMaker", "maxHeight", 576);
                            let next = match cur {
                                360 => 480,
                                480 => 576,
                                576 => 720,
                                _ => 360,
                            };
                            h.config_mut().set_value("gifMaker", "maxHeight", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "gifProviderSwitcher" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let prov = phoenix_darkcord::host().read().config().get_str("gifProviderSwitcher", "provider", "tenor");
                for p in ["tenor", "giphy", "klipy"] {
                    let active = prov.contains(p);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-gps-{p}")),
                            format!("{p}: {}", if active { "ON" } else { "OFF" }),
                            if active { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            h.config_mut().set_value("gifProviderSwitcher", "provider", serde_json::json!(p));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "githubRepos" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [("showStars", true), ("showLanguage", true)] {
                    let on = phoenix_darkcord::host().read().config().get_bool("githubRepos", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-ghr-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("githubRepos", k, def);
                            h.config_mut().set_value("githubRepos", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "globalBadges" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("showPrefix", true),
                    ("showSuffix", false),
                    ("showCustom", true),
                    ("showNekocord", true),
                    ("showReviewDB", true),
                    ("showAero", true),
                    ("showAliucord", true),
                    ("showRaincord", true),
                    ("showVelocity", true),
                    ("showEnmity", true),
                    ("showPaicord", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("globalBadges", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-gb-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("globalBadges", k, def);
                            h.config_mut().set_value("globalBadges", k, serde_json::json!(next));
                            // Match source mutual-exclusion between showPrefix and showSuffix
                            if next && k == "showPrefix" {
                                h.config_mut().set_value("globalBadges", "showSuffix", serde_json::json!(false));
                            } else if next && k == "showSuffix" {
                                h.config_mut().set_value("globalBadges", "showPrefix", serde_json::json!(false));
                            }
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let api_url = phoenix_darkcord::host().read().config().get_str("globalBadges", "apiUrl", "https://badges.equicord.org/");
                row = row.child(
                    div().text_xs().text_color(text_muted).child(format!("apiUrl: {api_url}")),
                );
                panel = panel.child(row);
            } else if sel_id == "greetStickerPicker" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let mode = phoenix_darkcord::host().read().config().get_str("greetStickerPicker", "greetMode", "Greet");
                row = row.child(
                    compact_btn("dc-cfg-gsp-mode", format!("greetMode: {mode}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("greetStickerPicker", "greetMode", "Greet");
                            let next = if cur == "Greet" { "Message" } else { "Greet" };
                            h.config_mut().set_value("greetStickerPicker", "greetMode", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "hideChatButtons" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [("color", false), ("open", false)] {
                    let on = phoenix_darkcord::host().read().config().get_bool("hideChatButtons", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-hcb-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("hideChatButtons", k, def);
                            h.config_mut().set_value("hideChatButtons", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "hideMessages" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let on = phoenix_darkcord::host().read().config().get_bool("hideMessages", "hidePopoverButton", false);
                row = row.child(
                    compact_btn(
                        "dc-cfg-hmsg-hpb",
                        format!("hidePopoverButton: {}", if on { "ON" } else { "OFF" }),
                        if on { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("hideMessages", "hidePopoverButton", false);
                        h.config_mut().set_value("hideMessages", "hidePopoverButton", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "hideServers" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let show_ind = phoenix_darkcord::host().read().config().get_bool("hideServers", "showIndicator", true);
                row = row.child(
                    compact_btn(
                        "dc-cfg-hs-ind",
                        format!("showIndicator: {}", if show_ind { "ON" } else { "OFF" }),
                        if show_ind { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("hideServers", "showIndicator", true);
                        h.config_mut().set_value("hideServers", "showIndicator", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                row = row.child(
                    compact_btn("dc-cfg-hs-reset", "Reset Hidden Servers", BtnKind::CriticalSecondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            h.config_mut().set_value("hideServers", "hiddenGuilds", serde_json::json!([]));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "hopOn" {
                let mut col = div().flex().flex_col().gap_1();
                let rx = phoenix_darkcord::host().read().config().get_str("hopOn", "regex", "hop on (?:fortnite|fn)");
                let url = phoenix_darkcord::host().read().config().get_str(
                    "hopOn",
                    "url",
                    "com.epicgames.launcher://apps/fn%3A4fe75bbc5a674f4f9b356b5c90567da5%3AFortnite?action=launch&silent=true",
                );
                col = col.child(div().text_xs().text_color(text_muted).child(format!("regex: {rx}")));
                col = col.child(div().text_xs().text_color(text_muted).child(format!("url: {url}")));
                col = col.child(
                    compact_btn("dc-cfg-hopon-reset", "Reset defaults", BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            h.config_mut().set_value("hopOn", "regex", serde_json::json!("hop on (?:fortnite|fn)"));
                            h.config_mut().set_value(
                                "hopOn",
                                "url",
                                serde_json::json!("com.epicgames.launcher://apps/fn%3A4fe75bbc5a674f4f9b356b5c90567da5%3AFortnite?action=launch&silent=true"),
                            );
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(col);
            } else if sel_id == "husk" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let fis = phoenix_darkcord::host().read().config().get_bool("husk", "findInServer", true);
                row = row.child(
                    compact_btn(
                        "dc-cfg-husk-fis",
                        format!("findInServer: {}", if fis { "ON" } else { "OFF" }),
                        if fis { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("husk", "findInServer", true);
                        h.config_mut().set_value("husk", "findInServer", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                let ename = phoenix_darkcord::host().read().config().get_str("husk", "emojiName", "husk");
                let eid = phoenix_darkcord::host().read().config().get_str("husk", "emojiID", "1026532993923293184");
                row = row.child(
                    div().text_xs().text_color(text_muted)
                        .child(format!("emoji: {ename} (ID: {eid})")),
                );
                panel = panel.child(row);
            } else if sel_id == "idleAutoRestart" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let on = phoenix_darkcord::host().read().config().get_bool("idleAutoRestart", "isEnabled", true);
                row = row.child(
                    compact_btn(
                        "dc-cfg-iar-en",
                        format!("isEnabled: {}", if on { "ON" } else { "OFF" }),
                        if on { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("idleAutoRestart", "isEnabled", true);
                        h.config_mut().set_value("idleAutoRestart", "isEnabled", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                let mins = phoenix_darkcord::host().read().config().get_usize("idleAutoRestart", "idleMinutes", 30);
                row = row.child(
                    compact_btn("dc-cfg-iar-mins", format!("idleMinutes: {mins}m"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("idleAutoRestart", "idleMinutes", 30);
                            let next = match cur {
                                5 => 10,
                                10 => 15,
                                15 => 30,
                                30 => 60,
                                60 => 120,
                                _ => 5,
                            };
                            h.config_mut().set_value("idleAutoRestart", "idleMinutes", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "ignoreActivities" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let mode = phoenix_darkcord::host().read().config().get_usize("ignoreActivities", "listMode", 0);
                let mode_lbl = if mode == 1 { "Blacklist" } else { "Whitelist" };
                row = row.child(
                    compact_btn("dc-cfg-ia-mode", format!("listMode: {mode_lbl}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("ignoreActivities", "listMode", 0);
                            let next = if cur == 1 { 0 } else { 1 };
                            h.config_mut().set_value("ignoreActivities", "listMode", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                for (k, def) in [
                    ("ignorePlaying", false),
                    ("ignoreStreaming", false),
                    ("ignoreListening", false),
                    ("ignoreWatching", false),
                    ("ignoreCompeting", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("ignoreActivities", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-ia-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("ignoreActivities", k, def);
                            h.config_mut().set_value("ignoreActivities", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let ids_list = phoenix_darkcord::host().read().config().get_str("ignoreActivities", "idsList", "");
                if !ids_list.is_empty() {
                    row = row.child(
                        div().text_xs().text_color(text_muted).child(format!("idsList: {ids_list}")),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "imageFilename" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let on = phoenix_darkcord::host().read().config().get_bool("imageFilename", "showFullUrl", false);
                row = row.child(
                    compact_btn(
                        "dc-cfg-ifn-url",
                        format!("showFullUrl: {}", if on { "ON" } else { "OFF" }),
                        if on { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("imageFilename", "showFullUrl", false);
                        h.config_mut().set_value("imageFilename", "showFullUrl", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "implicitRelationships" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let on = phoenix_darkcord::host().read().config().get_bool("implicitRelationships", "sortByAffinity", true);
                row = row.child(
                    compact_btn(
                        "dc-cfg-ir-aff",
                        format!("sortByAffinity: {}", if on { "ON" } else { "OFF" }),
                        if on { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("implicitRelationships", "sortByAffinity", true);
                        h.config_mut().set_value("implicitRelationships", "sortByAffinity", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "ingtoninator" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [("showIcon", true), ("isEnabled", true)] {
                    let on = phoenix_darkcord::host().read().config().get_bool("ingtoninator", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-ing-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("ingtoninator", k, def);
                            h.config_mut().set_value("ingtoninator", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "instantScreenshare" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("includeVideoDevices", false),
                    ("autoMute", false),
                    ("autoDeafen", false),
                    ("instantScreenshare", true),
                    ("keybindScreenshare", false),
                    ("focusDiscord", true),
                    ("toolboxManagement", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("instantScreenshare", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-iss-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("instantScreenshare", k, def);
                            h.config_mut().set_value("instantScreenshare", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "invisibleChat.desktop" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let pw = phoenix_darkcord::host().read().config().get_str("invisibleChat.desktop", "savedPasswords", "password, Password");
                row = row.child(
                    div().text_xs().text_color(text_muted).child(format!("savedPasswords: {pw}")),
                );
                row = row.child(
                    compact_btn("dc-cfg-ic-reset", "Reset savedPasswords", BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            h.config_mut().set_value("invisibleChat.desktop", "savedPasswords", serde_json::json!("password, Password"));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "inviteDefaults" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let dur = phoenix_darkcord::host().read().config().get_usize("inviteDefaults", "inviteDuration", 0);
                let dur_lbl = match dur {
                    1800 => "30m",
                    3600 => "1h",
                    21600 => "6h",
                    43200 => "12h",
                    86400 => "1d",
                    604800 => "7d",
                    _ => "Forever",
                };
                row = row.child(
                    compact_btn("dc-cfg-invd-dur", format!("inviteDuration: {dur_lbl}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("inviteDefaults", "inviteDuration", 0);
                            let next = match cur {
                                0 => 1800,
                                1800 => 3600,
                                3600 => 21600,
                                21600 => 43200,
                                43200 => 86400,
                                86400 => 604800,
                                _ => 0,
                            };
                            h.config_mut().set_value("inviteDefaults", "inviteDuration", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let uses = phoenix_darkcord::host().read().config().get_usize("inviteDefaults", "maxUses", 0);
                let uses_lbl = if uses == 0 { "Infinite".to_string() } else { uses.to_string() };
                row = row.child(
                    compact_btn("dc-cfg-invd-uses", format!("maxUses: {uses_lbl}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("inviteDefaults", "maxUses", 0);
                            let next = match cur {
                                0 => 1,
                                1 => 5,
                                5 => 10,
                                10 => 25,
                                25 => 50,
                                50 => 100,
                                _ => 0,
                            };
                            h.config_mut().set_value("inviteDefaults", "maxUses", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let temp = phoenix_darkcord::host().read().config().get_bool("inviteDefaults", "temporaryMembership", false);
                row = row.child(
                    compact_btn(
                        "dc-cfg-invd-temp",
                        format!("temporaryMembership: {}", if temp { "ON" } else { "OFF" }),
                        if temp { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("inviteDefaults", "temporaryMembership", false);
                        h.config_mut().set_value("inviteDefaults", "temporaryMembership", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "ircColors" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let light = phoenix_darkcord::host().read().config().get_usize("ircColors", "lightness", 70);
                row = row.child(
                    compact_btn("dc-cfg-irc-light", format!("lightness: {light}%"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("ircColors", "lightness", 70);
                            let next = match cur {
                                40 => 55,
                                55 => 70,
                                70 => 85,
                                _ => 40,
                            };
                            h.config_mut().set_value("ircColors", "lightness", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                for (k, def) in [
                    ("memberListColors", true),
                    ("applyColorOnlyToUsersWithoutColor", false),
                    ("applyColorOnlyInDms", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("ircColors", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-irc-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("ircColors", k, def);
                            h.config_mut().set_value("ircColors", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "jumpscare" {
                let mut col = div().flex().flex_col().gap_1();
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let ch = phoenix_darkcord::host().read().config().get_usize("jumpscare", "chance", 1000);
                row = row.child(
                    compact_btn("dc-cfg-js-chance", format!("chance: 1/{ch}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("jumpscare", "chance", 1000);
                            let next = match cur {
                                10 => 50,
                                50 => 100,
                                100 => 500,
                                500 => 1000,
                                _ => 10,
                            };
                            h.config_mut().set_value("jumpscare", "chance", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                row = row.child(
                    compact_btn("dc-cfg-js-reset", "Reset media URLs", BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            h.config_mut().set_value(
                                "jumpscare",
                                "imageSource",
                                serde_json::json!("https://github.com/Equicord/Equibored/blob/main/icons/jumpscare/troll.gif?raw=true"),
                            );
                            h.config_mut().set_value(
                                "jumpscare",
                                "audioSource",
                                serde_json::json!("https://github.com/Equicord/Equibored/raw/main/sounds/jumpscare/trollolol.mp3?raw=true"),
                            );
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let img = phoenix_darkcord::host().read().config().get_str(
                    "jumpscare",
                    "imageSource",
                    "https://github.com/Equicord/Equibored/blob/main/icons/jumpscare/troll.gif?raw=true",
                );
                let aud = phoenix_darkcord::host().read().config().get_str(
                    "jumpscare",
                    "audioSource",
                    "https://github.com/Equicord/Equibored/raw/main/sounds/jumpscare/trollolol.mp3?raw=true",
                );
                col = col.child(row);
                col = col.child(div().text_xs().text_color(text_muted).child(format!("imageSource: {img}")));
                col = col.child(div().text_xs().text_color(text_muted).child(format!("audioSource: {aud}")));
                panel = panel.child(col);
            } else if sel_id == "keyboardNavigation" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let hk = phoenix_darkcord::host().read().config().get_str("keyboardNavigation", "hotkey", "Control+Shift+P");
                row = row.child(
                    div().text_xs().text_color(text_muted).child(format!("hotkey: {hk}")),
                );
                row = row.child(
                    compact_btn("dc-cfg-kn-reset", "Reset hotkey", BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            h.config_mut().set_value("keyboardNavigation", "hotkey", serde_json::json!(["Control", "Shift", "P"]));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "keyboardSounds" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let vol = phoenix_darkcord::host().read().config().get_usize("keyboardSounds", "volume", 100);
                row = row.child(
                    compact_btn("dc-cfg-ks-vol", format!("volume: {vol}%"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("keyboardSounds", "volume", 100);
                            let next = match cur {
                                0 => 25,
                                25 => 50,
                                50 => 75,
                                75 => 100,
                                _ => 0,
                            };
                            h.config_mut().set_value("keyboardSounds", "volume", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let pack = phoenix_darkcord::host().read().config().get_str("keyboardSounds", "soundPack", "operagx");
                row = row.child(
                    compact_btn("dc-cfg-ks-pack", format!("soundPack: {pack}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("keyboardSounds", "soundPack", "operagx");
                            let next = if cur == "operagx" { "osu" } else { "operagx" };
                            h.config_mut().set_value("keyboardSounds", "soundPack", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "keywordNotify" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let ib = phoenix_darkcord::host().read().config().get_bool("keywordNotify", "ignoreBots", true);
                row = row.child(
                    compact_btn(
                        "dc-cfg-kwn-ib",
                        format!("ignoreBots: {}", if ib { "ON" } else { "OFF" }),
                        if ib { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("keywordNotify", "ignoreBots", true);
                        h.config_mut().set_value("keywordNotify", "ignoreBots", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                let keep = phoenix_darkcord::host().read().config().get_usize("keywordNotify", "amountToKeep", 50);
                row = row.child(
                    compact_btn("dc-cfg-kwn-keep", format!("amountToKeep: {keep}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("keywordNotify", "amountToKeep", 50);
                            let next = match cur {
                                25 => 50,
                                50 => 100,
                                100 => 200,
                                _ => 25,
                            };
                            h.config_mut().set_value("keywordNotify", "amountToKeep", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                row = row.child(
                    div().text_xs().text_color(text_muted).child("Keyword/regex rules stored in Darkcord plugin config."),
                );
                panel = panel.child(row);
            } else if sel_id == "lastfmRichPresence" {
                let mut col = div().flex().flex_col().gap_1();
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("shareUsername", false),
                    ("clickableLinks", true),
                    ("hideWithSpotify", true),
                    ("hideWithActivity", false),
                    ("useListeningStatus", false),
                    ("showLastFmLogo", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("lastfmRichPresence", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-lfm-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("lastfmRichPresence", k, def);
                            h.config_mut().set_value("lastfmRichPresence", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let sdt = phoenix_darkcord::host().read().config().get_str("lastfmRichPresence", "statusDisplayType", "artist");
                row = row.child(
                    compact_btn("dc-cfg-lfm-sdt", format!("statusDisplayType: {sdt}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("lastfmRichPresence", "statusDisplayType", "artist");
                            let next = match cur.as_str() {
                                "off" => "artist",
                                "artist" => "track",
                                _ => "off",
                            };
                            h.config_mut().set_value("lastfmRichPresence", "statusDisplayType", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let nf = phoenix_darkcord::host().read().config().get_str("lastfmRichPresence", "nameFormat", "status-name");
                row = row.child(
                    compact_btn("dc-cfg-lfm-nf", format!("nameFormat: {nf}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("lastfmRichPresence", "nameFormat", "status-name");
                            let next = match cur.as_str() {
                                "status-name" => "artist-first",
                                "artist-first" => "song-first",
                                "song-first" => "artist-only",
                                "artist-only" => "song-only",
                                "song-only" => "album-name",
                                _ => "status-name",
                            };
                            h.config_mut().set_value("lastfmRichPresence", "nameFormat", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let ma = phoenix_darkcord::host().read().config().get_str("lastfmRichPresence", "missingArt", "lastfmLogo");
                row = row.child(
                    compact_btn("dc-cfg-lfm-ma", format!("missingArt: {ma}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("lastfmRichPresence", "missingArt", "lastfmLogo");
                            let next = if cur == "lastfmLogo" { "placeholder" } else { "lastfmLogo" };
                            h.config_mut().set_value("lastfmRichPresence", "missingArt", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let user = phoenix_darkcord::host().read().config().get_str("lastfmRichPresence", "username", "");
                let sname = phoenix_darkcord::host().read().config().get_str("lastfmRichPresence", "statusName", "some music");
                col = col.child(row);
                col = col.child(
                    div().text_xs().text_color(text_muted)
                        .child(format!("username: {} | statusName: {sname}", if user.is_empty() { "(not set)" } else { user.as_str() })),
                );
                panel = panel.child(col);
            } else if sel_id == "limitlessScreenshare" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let fps = phoenix_darkcord::host().read().config().get_usize("limitlessScreenshare", "maxFPS", 120);
                row = row.child(
                    compact_btn("dc-cfg-lss-fps", format!("maxFPS: {fps}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("limitlessScreenshare", "maxFPS", 120);
                            let next = match cur {
                                60 => 90,
                                90 => 120,
                                120 => 144,
                                144 => 240,
                                _ => 60,
                            };
                            h.config_mut().set_value("limitlessScreenshare", "maxFPS", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let res = phoenix_darkcord::host().read().config().get_usize("limitlessScreenshare", "maxResolution", 1080);
                row = row.child(
                    compact_btn("dc-cfg-lss-res", format!("maxResolution: {res}p"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("limitlessScreenshare", "maxResolution", 1080);
                            let next = match cur {
                                720 => 1080,
                                1080 => 1440,
                                1440 => 2160,
                                _ => 720,
                            };
                            h.config_mut().set_value("limitlessScreenshare", "maxResolution", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let rr = phoenix_darkcord::host().read().config().get_bool("limitlessScreenshare", "roundResolution", false);
                row = row.child(
                    compact_btn(
                        "dc-cfg-lss-rr",
                        format!("roundResolution: {}", if rr { "ON" } else { "OFF" }),
                        if rr { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("limitlessScreenshare", "roundResolution", false);
                        h.config_mut().set_value("limitlessScreenshare", "roundResolution", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "loadingQuotes" {
                let mut col = div().flex().flex_col().gap_1();
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("replaceEvents", true),
                    ("enablePluginPresetQuotes", true),
                    ("enableDiscordPresetQuotes", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("loadingQuotes", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-lq-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("loadingQuotes", k, def);
                            h.config_mut().set_value("loadingQuotes", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let delim = phoenix_darkcord::host().read().config().get_str("loadingQuotes", "additionalQuotesDelimiter", "|");
                col = col.child(row);
                col = col.child(div().text_xs().text_color(text_muted).child(format!("additionalQuotesDelimiter: {delim}")));
                panel = panel.child(col);
            } else if sel_id == "loginWithQR" {
                let row = div().flex().flex_row().flex_wrap().gap_2().items_center()
                    .child(
                        div().text_xs().text_color(text_muted)
                            .child("Enable plugin to scan a login QR code from User Settings → Scan QR Code."),
                    );
                panel = panel.child(row);
            } else if sel_id == "mediaPlaybackSpeed" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, id) in [
                    ("defaultVoiceMessageSpeed", "dc-cfg-mps-voice"),
                    ("defaultVideoSpeed", "dc-cfg-mps-video"),
                    ("defaultAudioSpeed", "dc-cfg-mps-audio"),
                ] {
                    let cur_s = phoenix_darkcord::host().read().config().get_str("mediaPlaybackSpeed", k, "1");
                    row = row.child(
                        compact_btn(id, format!("{k}: {cur_s}x"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_str("mediaPlaybackSpeed", k, "1");
                                let next = match cur.as_str() {
                                    "0.5" => "0.75",
                                    "0.75" => "1",
                                    "1" => "1.25",
                                    "1.25" => "1.5",
                                    "1.5" => "2",
                                    _ => "0.5",
                                };
                                h.config_mut().set_value("mediaPlaybackSpeed", k, serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "mentionAvatars" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let on = phoenix_darkcord::host().read().config().get_bool("mentionAvatars", "showAtSymbol", true);
                row = row.child(
                    compact_btn(
                        "dc-cfg-ma-at",
                        format!("showAtSymbol: {}", if on { "ON" } else { "OFF" }),
                        if on { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("mentionAvatars", "showAtSymbol", true);
                        h.config_mut().set_value("mentionAvatars", "showAtSymbol", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "messageBurst" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let tp = phoenix_darkcord::host().read().config().get_usize("messageBurst", "timePeriod", 3);
                row = row.child(
                    compact_btn("dc-cfg-mb-tp", format!("timePeriod: {tp}s"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("messageBurst", "timePeriod", 3);
                            let next = match cur {
                                1 => 2,
                                2 => 3,
                                3 => 5,
                                5 => 10,
                                _ => 1,
                            };
                            h.config_mut().set_value("messageBurst", "timePeriod", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                for (k, def) in [("shouldMergeWithAttachment", false), ("useSpace", false)] {
                    let on = phoenix_darkcord::host().read().config().get_bool("messageBurst", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-mb-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("messageBurst", k, def);
                            h.config_mut().set_value("messageBurst", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "messageClickActions" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let sc = phoenix_darkcord::host().read().config().get_str("messageClickActions", "singleClickAction", "DELETE");
                let dc = phoenix_darkcord::host().read().config().get_str("messageClickActions", "doubleClickAction", "EDIT");
                let dco = phoenix_darkcord::host().read().config().get_str("messageClickActions", "doubleClickOthersAction", "REPLY");
                let tc = phoenix_darkcord::host().read().config().get_str("messageClickActions", "tripleClickAction", "REACT");
                for (k, cur_val, id) in [
                    ("singleClickAction", sc, "dc-cfg-mca-sc"),
                    ("doubleClickAction", dc, "dc-cfg-mca-dc"),
                    ("doubleClickOthersAction", dco, "dc-cfg-mca-dco"),
                    ("tripleClickAction", tc, "dc-cfg-mca-tc"),
                ] {
                    row = row.child(
                        compact_btn(id, format!("{k}: {cur_val}"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_str("messageClickActions", k, "NONE");
                                let next = match cur.as_str() {
                                    "NONE" => "EDIT",
                                    "EDIT" => "REPLY",
                                    "REPLY" => "DELETE",
                                    "DELETE" => "REACT",
                                    _ => "NONE",
                                };
                                h.config_mut().set_value("messageClickActions", k, serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    );
                }
                for (k, def) in [("addAdditionalReacts", false), ("disableInDms", false)] {
                    let on = phoenix_darkcord::host().read().config().get_bool("messageClickActions", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-mca-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("messageClickActions", k, def);
                            h.config_mut().set_value("messageClickActions", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let emoji = phoenix_darkcord::host().read().config().get_str("messageClickActions", "reactEmoji", "💀");
                row = row.child(
                    div().text_xs().text_color(text_muted).child(format!("reactEmoji: {emoji}")),
                );
                panel = panel.child(row);
            } else if sel_id == "messageColors" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let rt = phoenix_darkcord::host().read().config().get_usize("messageColors", "renderType", 1);
                let rt_lbl = match rt {
                    0 => "BLOCK",
                    2 => "BACKGROUND",
                    _ => "FOREGROUND",
                };
                row = row.child(
                    compact_btn("dc-cfg-mcol-rt", format!("renderType: {rt_lbl}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("messageColors", "renderType", 1);
                            let next = match cur {
                                1 => 0,
                                0 => 2,
                                _ => 1,
                            };
                            h.config_mut().set_value("messageColors", "renderType", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let bv = phoenix_darkcord::host().read().config().get_usize("messageColors", "blockView", 1);
                let bv_lbl = match bv {
                    0 => "LEFT",
                    2 => "BOTH",
                    _ => "RIGHT",
                };
                row = row.child(
                    compact_btn("dc-cfg-mcol-bv", format!("blockView: {bv_lbl}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("messageColors", "blockView", 1);
                            let next = match cur {
                                1 => 0,
                                0 => 2,
                                _ => 1,
                            };
                            h.config_mut().set_value("messageColors", "blockView", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let short_hex = phoenix_darkcord::host().read().config().get_bool("messageColors", "enableShortHexCodes", true);
                row = row.child(
                    compact_btn(
                        "dc-cfg-mcol-hex",
                        format!("enableShortHexCodes: {}", if short_hex { "ON" } else { "OFF" }),
                        if short_hex { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("messageColors", "enableShortHexCodes", true);
                        h.config_mut().set_value("messageColors", "enableShortHexCodes", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "messageFetchTimer" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [("showIcon", true), ("showMs", true)] {
                    let on = phoenix_darkcord::host().read().config().get_bool("messageFetchTimer", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-mft-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("messageFetchTimer", k, def);
                            h.config_mut().set_value("messageFetchTimer", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let col_hex = phoenix_darkcord::host().read().config().get_str("messageFetchTimer", "iconColor", "#00d166");
                row = row.child(
                    div().text_xs().text_color(text_muted).child(format!("iconColor: {col_hex}")),
                );
                panel = panel.child(row);
            } else if sel_id == "messageLatency" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let lat = phoenix_darkcord::host().read().config().get_usize("messageLatency", "latency", 2);
                row = row.child(
                    compact_btn("dc-cfg-mlat-thr", format!("latency: {lat}s"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("messageLatency", "latency", 2);
                            let next = match cur {
                                1 => 2,
                                2 => 3,
                                3 => 5,
                                5 => 10,
                                _ => 1,
                            };
                            h.config_mut().set_value("messageLatency", "latency", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                for (k, def) in [
                    ("detectDiscordKotlin", true),
                    ("showMillis", false),
                    ("ignoreSelf", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("messageLatency", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-mlat-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("messageLatency", k, def);
                            h.config_mut().set_value("messageLatency", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "messageLinkEmbeds" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let bg = phoenix_darkcord::host().read().config().get_bool("messageLinkEmbeds", "messageBackgroundColor", false);
                row = row.child(
                    compact_btn(
                        "dc-cfg-mle-bg",
                        format!("messageBackgroundColor: {}", if bg { "ON" } else { "OFF" }),
                        if bg { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("messageLinkEmbeds", "messageBackgroundColor", false);
                        h.config_mut().set_value("messageLinkEmbeds", "messageBackgroundColor", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                let ae = phoenix_darkcord::host().read().config().get_str("messageLinkEmbeds", "automodEmbeds", "never");
                row = row.child(
                    compact_btn("dc-cfg-mle-ae", format!("automodEmbeds: {ae}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("messageLinkEmbeds", "automodEmbeds", "never");
                            let next = match cur.as_str() {
                                "never" => "prefer",
                                "prefer" => "always",
                                _ => "never",
                            };
                            h.config_mut().set_value("messageLinkEmbeds", "automodEmbeds", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let lm = phoenix_darkcord::host().read().config().get_str("messageLinkEmbeds", "listMode", "blacklist");
                row = row.child(
                    compact_btn("dc-cfg-mle-lm", format!("listMode: {lm}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("messageLinkEmbeds", "listMode", "blacklist");
                            let next = if cur == "blacklist" { "whitelist" } else { "blacklist" };
                            h.config_mut().set_value("messageLinkEmbeds", "listMode", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                row = row.child(
                    compact_btn("dc-cfg-mle-clr", "Clear cache", BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            h.config_mut().set_value("messageLinkEmbeds", "cacheClearedAt", serde_json::json!(0));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let id_list = phoenix_darkcord::host().read().config().get_str("messageLinkEmbeds", "idList", "");
                if !id_list.is_empty() {
                    row = row.child(div().text_xs().text_color(text_muted).child(format!("idList: {id_list}")));
                }
                panel = panel.child(row);
            } else if sel_id == "messageLinkTooltip" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [("onLink", true), ("onReply", true), ("onForward", true)] {
                    let on = phoenix_darkcord::host().read().config().get_bool("messageLinkTooltip", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-mlt-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("messageLinkTooltip", k, def);
                            h.config_mut().set_value("messageLinkTooltip", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let disp = phoenix_darkcord::host().read().config().get_str("messageLinkTooltip", "display", "auto");
                row = row.child(
                    compact_btn("dc-cfg-mlt-disp", format!("display: {disp}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("messageLinkTooltip", "display", "auto");
                            let next = match cur.as_str() {
                                "auto" => "compact",
                                "compact" => "cozy",
                                _ => "auto",
                            };
                            h.config_mut().set_value("messageLinkTooltip", "display", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "messageNotifier" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let users = phoenix_darkcord::host().read().config().get_str("messageNotifier", "users", "");
                row = row.child(
                    div().text_xs().text_color(text_muted)
                        .child(format!("users: {}", if users.is_empty() { "(none)" } else { users.as_str() })),
                );
                row = row.child(
                    compact_btn("dc-cfg-mn-clr", "Clear users", BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            h.config_mut().set_value("messageNotifier", "users", serde_json::json!(""));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "messagePeek" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let hm = phoenix_darkcord::host().read().config().get_bool("messagePeek", "hideMuted", false);
                row = row.child(
                    compact_btn(
                        "dc-cfg-mpeek-hm",
                        format!("hideMuted: {}", if hm { "ON" } else { "OFF" }),
                        if hm { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("messagePeek", "hideMuted", false);
                        h.config_mut().set_value("messagePeek", "hideMuted", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "messageTranslate" {
                let mut col = div().flex().flex_col().gap_1();
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let lang = phoenix_darkcord::host().read().config().get_str("messageTranslate", "targetLanguage", "en");
                row = row.child(
                    compact_btn("dc-cfg-mtr-lang", format!("targetLanguage: {lang}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("messageTranslate", "targetLanguage", "en");
                            let next = match cur.as_str() {
                                "en" => "es",
                                "es" => "fr",
                                "fr" => "de",
                                "de" => "ja",
                                _ => "en",
                            };
                            h.config_mut().set_value("messageTranslate", "targetLanguage", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let conf = phoenix_darkcord::host().read().config().get_str("messageTranslate", "confidenceRequirement", "0.8");
                row = row.child(
                    compact_btn("dc-cfg-mtr-conf", format!("confidenceRequirement: {conf}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("messageTranslate", "confidenceRequirement", "0.8");
                            let next = match cur.as_str() {
                                "0.5" => "0.7",
                                "0.7" => "0.8",
                                "0.8" => "0.9",
                                _ => "0.5",
                            };
                            h.config_mut().set_value("messageTranslate", "confidenceRequirement", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                for (k, def) in [
                    ("autoTranslate", true),
                    ("skipOwnMessages", true),
                    ("skipBotMessages", false),
                    ("showIndicator", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("messageTranslate", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-mtr-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("messageTranslate", k, def);
                            h.config_mut().set_value("messageTranslate", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                col = col.child(row);
                col = col.child(
                    div().text_xs().text_color(text_muted)
                        .child("Ignored guild/channel/user ID lists read from Darkcord plugin config."),
                );
                panel = panel.child(col);
            } else if sel_id == "middleClickTweaks" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let open_s = phoenix_darkcord::host().read().config().get_str("middleClickTweaks", "openScope", "none");
                row = row.child(
                    compact_btn("dc-cfg-mct-open", format!("openScope: {open_s}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("middleClickTweaks", "openScope", "none");
                            let next = match cur.as_str() {
                                "none" => "links",
                                "links" => "media",
                                "media" => "both",
                                _ => "none",
                            };
                            h.config_mut().set_value("middleClickTweaks", "openScope", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let paste_s = phoenix_darkcord::host().read().config().get_str("middleClickTweaks", "pasteScope", "always");
                row = row.child(
                    compact_btn("dc-cfg-mct-paste", format!("pasteScope: {paste_s}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("middleClickTweaks", "pasteScope", "always");
                            let next = if cur == "always" { "focus" } else { "always" };
                            h.config_mut().set_value("middleClickTweaks", "pasteScope", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let thr = phoenix_darkcord::host().read().config().get_usize("middleClickTweaks", "pasteThreshold", 100);
                row = row.child(
                    compact_btn("dc-cfg-mct-thr", format!("pasteThreshold: {thr}ms"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("middleClickTweaks", "pasteThreshold", 100);
                            let next = match cur {
                                50 => 100,
                                100 => 200,
                                200 => 500,
                                _ => 50,
                            };
                            h.config_mut().set_value("middleClickTweaks", "pasteThreshold", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "moreQuickReactions" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let rc = phoenix_darkcord::host().read().config().get_usize("moreQuickReactions", "reactionCount", 5);
                row = row.child(
                    compact_btn("dc-cfg-mqr-rc", format!("reactionCount: {rc}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("moreQuickReactions", "reactionCount", 5);
                            let next = match cur {
                                3 => 5,
                                5 => 8,
                                8 => 12,
                                12 => 20,
                                20 => 42,
                                _ => 3,
                            };
                            h.config_mut().set_value("moreQuickReactions", "reactionCount", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let rows = phoenix_darkcord::host().read().config().get_usize("moreQuickReactions", "rows", 2);
                row = row.child(
                    compact_btn("dc-cfg-mqr-rows", format!("rows: {rows}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("moreQuickReactions", "rows", 2);
                            let next = if cur >= 8 { 1 } else { cur + 1 };
                            h.config_mut().set_value("moreQuickReactions", "rows", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let cols = phoenix_darkcord::host().read().config().get_usize("moreQuickReactions", "columns", 4);
                row = row.child(
                    compact_btn("dc-cfg-mqr-cols", format!("columns: {cols}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("moreQuickReactions", "columns", 4);
                            let next = if cur >= 12 { 3 } else { cur + 1 };
                            h.config_mut().set_value("moreQuickReactions", "columns", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                for (k, def) in [("frequentEmojis", true), ("compactMode", false), ("scroll", true)] {
                    let on = phoenix_darkcord::host().read().config().get_bool("moreQuickReactions", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-mqr-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("moreQuickReactions", k, def);
                            h.config_mut().set_value("moreQuickReactions", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "moreStickers" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let ptu = phoenix_darkcord::host().read().config().get_bool("moreStickers", "promptToUpload", false);
                row = row.child(
                    compact_btn(
                        "dc-cfg-ms-ptu",
                        format!("promptToUpload: {}", if ptu { "ON" } else { "OFF" }),
                        if ptu { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("moreStickers", "promptToUpload", false);
                        h.config_mut().set_value("moreStickers", "promptToUpload", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                row = row.child(
                    div().text_xs().text_color(text_muted)
                        .child("External sticker packs configured in Darkcord plugin settings."),
                );
                panel = panel.child(row);
            } else if sel_id == "moreUserTags" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("dontShowForBots", false),
                    ("dontShowBotTag", false),
                    ("showWebhookTagFully", false),
                    ("noAppsAllowed", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("moreUserTags", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-mut-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("moreUserTags", k, def);
                            h.config_mut().set_value("moreUserTags", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                row = row.child(
                    div().text_xs().text_color(text_muted)
                        .child("Per-tag customization (OWNER/ADMIN/MOD/STAFF/etc.) stored in plugin config."),
                );
                panel = panel.child(row);
            } else if sel_id == "newGuildSettings" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let msgs = phoenix_darkcord::host().read().config().get_usize("newGuildSettings", "messages", 3);
                let msgs_lbl = match msgs {
                    0 => "All messages",
                    1 => "Only @mentions",
                    2 => "Nothing",
                    _ => "Server default",
                };
                row = row.child(
                    compact_btn("dc-cfg-ngs-msgs", format!("messages: {msgs_lbl}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("newGuildSettings", "messages", 3);
                            let next = (cur + 1) % 4;
                            h.config_mut().set_value("newGuildSettings", "messages", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                for (k, def) in [
                    ("guild", true),
                    ("everyone", true),
                    ("role", true),
                    ("highlights", true),
                    ("events", true),
                    ("showAllChannels", true),
                    ("mobilePush", true),
                    ("voiceChannels", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("newGuildSettings", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-ngs-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("newGuildSettings", k, def);
                            h.config_mut().set_value("newGuildSettings", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "noMosaic" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let on = phoenix_darkcord::host().read().config().get_bool("noMosaic", "inlineVideo", true);
                row = row.child(
                    compact_btn(
                        "dc-cfg-nm-iv",
                        format!("inlineVideo: {}", if on { "ON" } else { "OFF" }),
                        if on { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("noMosaic", "inlineVideo", true);
                        h.config_mut().set_value("noMosaic", "inlineVideo", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "noPendingCount" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("hideFriendRequestsCount", true),
                    ("hideMessageRequestsCount", true),
                    ("hidePremiumOffersCount", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("noPendingCount", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-npc-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("noPendingCount", k, def);
                            h.config_mut().set_value("noPendingCount", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "noReplyMention" {
                let mut col = div().flex().flex_col().gap_1();
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let spl = phoenix_darkcord::host().read().config().get_bool("noReplyMention", "shouldPingListed", true);
                row = row.child(
                    compact_btn(
                        "dc-cfg-nrm-spl",
                        format!("shouldPingListed: {}", if spl { "Only ping listed" } else { "Do not ping listed" }),
                        if spl { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("noReplyMention", "shouldPingListed", true);
                        h.config_mut().set_value("noReplyMention", "shouldPingListed", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                let inv = phoenix_darkcord::host().read().config().get_bool("noReplyMention", "inverseShiftReply", false);
                row = row.child(
                    compact_btn(
                        "dc-cfg-nrm-inv",
                        format!("inverseShiftReply: {}", if inv { "ON" } else { "OFF" }),
                        if inv { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("noReplyMention", "inverseShiftReply", false);
                        h.config_mut().set_value("noReplyMention", "inverseShiftReply", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                let ulist = phoenix_darkcord::host().read().config().get_str("noReplyMention", "userList", "");
                let rlist = phoenix_darkcord::host().read().config().get_str("noReplyMention", "roleList", "");
                col = col.child(row);
                col = col.child(
                    div().text_xs().text_color(text_muted)
                        .child(format!("userList: {} | roleList: {}", if ulist.is_empty() { "(empty)" } else { ulist.as_str() }, if rlist.is_empty() { "(empty)" } else { rlist.as_str() })),
                );
                panel = panel.child(col);
            } else if sel_id == "noServerEmojis" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let mode = phoenix_darkcord::host().read().config().get_str("noServerEmojis", "shownEmojis", "onlyUnicode");
                row = row.child(
                    compact_btn("dc-cfg-nse-mode", format!("shownEmojis: {mode}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("noServerEmojis", "shownEmojis", "onlyUnicode");
                            let next = match cur.as_str() {
                                "onlyUnicode" => "currentServer",
                                "currentServer" => "all",
                                _ => "onlyUnicode",
                            };
                            h.config_mut().set_value("noServerEmojis", "shownEmojis", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "onePingPerDM" {
                let mut col = div().flex().flex_col().gap_1();
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let cta = phoenix_darkcord::host().read().config().get_str("onePingPerDM", "channelToAffect", "both_dms");
                row = row.child(
                    compact_btn("dc-cfg-oppd-cta", format!("channelToAffect: {cta}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("onePingPerDM", "channelToAffect", "both_dms");
                            let next = match cur.as_str() {
                                "both_dms" => "user_dm",
                                "user_dm" => "group_dm",
                                _ => "both_dms",
                            };
                            h.config_mut().set_value("onePingPerDM", "channelToAffect", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                for (k, def) in [
                    ("allowMentions", false),
                    ("allowEveryone", false),
                    ("alwaysPlaySound", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("onePingPerDM", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-oppd-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("onePingPerDM", k, def);
                            h.config_mut().set_value("onePingPerDM", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let iu = phoenix_darkcord::host().read().config().get_str("onePingPerDM", "ignoreUsers", "");
                col = col.child(row);
                if !iu.is_empty() {
                    col = col.child(div().text_xs().text_color(text_muted).child(format!("ignoreUsers: {iu}")));
                }
                panel = panel.child(col);
            } else if sel_id == "openInMpv" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let on = phoenix_darkcord::host().read().config().get_bool("openInMpv", "openOnClick", false);
                row = row.child(
                    compact_btn(
                        "dc-cfg-mpv-ooc",
                        format!("openOnClick: {}", if on { "ON" } else { "OFF" }),
                        if on { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("openInMpv", "openOnClick", false);
                        h.config_mut().set_value("openInMpv", "openOnClick", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "orbolayBridge" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let port = phoenix_darkcord::host().read().config().get_usize("orbolayBridge", "port", 6888);
                row = row.child(
                    compact_btn("dc-cfg-orb-port", format!("port: {port}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("orbolayBridge", "port", 6888);
                            let next = match cur {
                                6888 => 6889,
                                6889 => 7888,
                                7888 => 8888,
                                _ => 6888,
                            };
                            h.config_mut().set_value("orbolayBridge", "port", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                for (k, def, id) in [
                    ("messageAlignment", "topright", "dc-cfg-orb-ma"),
                    ("userAlignment", "topleft", "dc-cfg-orb-ua"),
                ] {
                    let al = phoenix_darkcord::host().read().config().get_str("orbolayBridge", k, def);
                    row = row.child(
                        compact_btn(id, format!("{k}: {al}"), BtnKind::Secondary)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_str("orbolayBridge", k, def);
                                let next = match cur.as_str() {
                                    "topleft" => "topright",
                                    "topright" => "bottomleft",
                                    "bottomleft" => "bottomright",
                                    _ => "topleft",
                                };
                                h.config_mut().set_value("orbolayBridge", k, serde_json::json!(next));
                                let _ = h.save_config();
                                cx.notify();
                            })),
                    );
                }
                for (k, def) in [
                    ("isKeybindEnabled", true),
                    ("voiceSemitransparent", true),
                    ("messagesSemitransparent", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("orbolayBridge", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-orb-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("orbolayBridge", k, def);
                            h.config_mut().set_value("orbolayBridge", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "overrideForumDefaults" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let lay = phoenix_darkcord::host().read().config().get_usize("overrideForumDefaults", "defaultLayout", 1);
                let lay_lbl = if lay == 2 { "Gallery" } else { "List" };
                row = row.child(
                    compact_btn("dc-cfg-ofd-lay", format!("defaultLayout: {lay_lbl}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("overrideForumDefaults", "defaultLayout", 1);
                            let next = if cur == 2 { 1 } else { 2 };
                            h.config_mut().set_value("overrideForumDefaults", "defaultLayout", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let sort = phoenix_darkcord::host().read().config().get_usize("overrideForumDefaults", "defaultSortOrder", 0);
                let sort_lbl = if sort == 1 { "Date Posted" } else { "Recently Active" };
                row = row.child(
                    compact_btn("dc-cfg-ofd-sort", format!("defaultSortOrder: {sort_lbl}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("overrideForumDefaults", "defaultSortOrder", 0);
                            let next = if cur == 1 { 0 } else { 1 };
                            h.config_mut().set_value("overrideForumDefaults", "defaultSortOrder", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "partyMode" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let inten = phoenix_darkcord::host().read().config().get_usize("partyMode", "superIntensePartyMode", 0);
                let inten_lbl = match inten {
                    1 => "Better",
                    2 => "Project X",
                    _ => "Normal",
                };
                row = row.child(
                    compact_btn("dc-cfg-pm-int", format!("superIntensePartyMode: {inten_lbl}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("partyMode", "superIntensePartyMode", 0);
                            let next = (cur + 1) % 3;
                            h.config_mut().set_value("partyMode", "superIntensePartyMode", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "permissionFreeWill" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [("lockout", true), ("onboarding", true)] {
                    let on = phoenix_darkcord::host().read().config().get_bool("permissionFreeWill", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-pfw-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("permissionFreeWill", k, def);
                            h.config_mut().set_value("permissionFreeWill", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "permissionsViewer" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let ord = phoenix_darkcord::host().read().config().get_usize("permissionsViewer", "permissionsSortOrder", 0);
                let ord_lbl = if ord == 1 { "Lowest Role" } else { "Highest Role" };
                row = row.child(
                    compact_btn("dc-cfg-pv-ord", format!("permissionsSortOrder: {ord_lbl}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("permissionsViewer", "permissionsSortOrder", 0);
                            let next = if cur == 1 { 0 } else { 1 };
                            h.config_mut().set_value("permissionsViewer", "permissionsSortOrder", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "pictureInPicture" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let lp = phoenix_darkcord::host().read().config().get_bool("pictureInPicture", "loop", true);
                row = row.child(
                    compact_btn(
                        "dc-cfg-pip-loop",
                        format!("loop: {}", if lp { "ON" } else { "OFF" }),
                        if lp { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("pictureInPicture", "loop", true);
                        h.config_mut().set_value("pictureInPicture", "loop", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "pingNotifications" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("friends", false),
                    ("mentions", true),
                    ("dms", true),
                    ("showInActive", false),
                    ("ignoreMuted", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("pingNotifications", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-pn-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("pingNotifications", k, def);
                            h.config_mut().set_value("pingNotifications", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "profileSets" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let sz = phoenix_darkcord::host().read().config().get_usize("profileSets", "avatarSize", 56);
                row = row.child(
                    compact_btn("dc-cfg-ps-sz", format!("avatarSize: {sz}px"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("profileSets", "avatarSize", 56);
                            let next = match cur {
                                56 => 64,
                                64 => 72,
                                72 => 80,
                                80 => 88,
                                88 => 96,
                                _ => 56,
                            };
                            h.config_mut().set_value("profileSets", "avatarSize", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "questify" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("disableQuestsEverything", false),
                    ("disableRelocationNotices", false),
                    ("disableSponsoredBanner", false),
                    ("disableAccountPanelPromo", false),
                    ("disableAccountPanelQuestProgress", false),
                    ("disableOrbsAndQuestsBadges", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("questify", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-qst-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("questify", k, def);
                            h.config_mut().set_value("questify", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "quickReply" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let sm = phoenix_darkcord::host().read().config().get_usize("quickReply", "shouldMention", 2);
                let sm_lbl = match sm {
                    0 => "Disabled",
                    1 => "Enabled",
                    _ => "Follow NoReplyMention",
                };
                row = row.child(
                    compact_btn("dc-cfg-qr-sm", format!("shouldMention: {sm_lbl}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("quickReply", "shouldMention", 2);
                            let next = (cur + 1) % 3;
                            h.config_mut().set_value("quickReply", "shouldMention", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let ib = phoenix_darkcord::host().read().config().get_bool("quickReply", "ignoreBlockedAndIgnored", true);
                row = row.child(
                    compact_btn(
                        "dc-cfg-qr-ib",
                        format!("ignoreBlockedAndIgnored: {}", if ib { "ON" } else { "OFF" }),
                        if ib { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("quickReply", "ignoreBlockedAndIgnored", true);
                        h.config_mut().set_value("quickReply", "ignoreBlockedAndIgnored", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "quickThemeSwitcher.discordDesktop" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let so = phoenix_darkcord::host().read().config().get_str("quickThemeSwitcher.discordDesktop", "sortOrder", "alphabetical");
                row = row.child(
                    compact_btn("dc-cfg-qts-so", format!("sortOrder: {so}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("quickThemeSwitcher.discordDesktop", "sortOrder", "alphabetical");
                            let next = match cur.as_str() {
                                "alphabetical" => "reverse",
                                "reverse" => "recent",
                                _ => "alphabetical",
                            };
                            h.config_mut().set_value("quickThemeSwitcher.discordDesktop", "sortOrder", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                for (k, def) in [
                    ("includeLocal", true),
                    ("includeOnline", true),
                    ("autoRefresh", true),
                    ("showNotifications", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("quickThemeSwitcher.discordDesktop", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-qts-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("quickThemeSwitcher.discordDesktop", k, def);
                            h.config_mut().set_value("quickThemeSwitcher.discordDesktop", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "quoter" {
                let mut col = div().flex().flex_col().gap_1();
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let font = phoenix_darkcord::host().read().config().get_usize("quoter", "quoteFont", 0);
                let font_lbl = match font {
                    1 => "Open Sans",
                    2 => "Momo Signature",
                    3 => "Lora",
                    4 => "Merriweather",
                    _ => "M PLUS Rounded 1c",
                };
                row = row.child(
                    compact_btn("dc-cfg-qtr-font", format!("quoteFont: {font_lbl}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("quoter", "quoteFont", 0);
                            let next = (cur + 1) % 5;
                            h.config_mut().set_value("quoter", "quoteFont", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                for (k, def) in [("grayscale", true), ("showWatermark", false), ("saveAsGif", false)] {
                    let on = phoenix_darkcord::host().read().config().get_bool("quoter", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-qtr-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("quoter", k, def);
                            h.config_mut().set_value("quoter", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let wm = phoenix_darkcord::host().read().config().get_str("quoter", "watermark", "Made with Equicord");
                col = col.child(row);
                col = col.child(div().text_xs().text_color(text_muted).child(format!("watermark: {wm}")));
                panel = panel.child(col);
            } else if sel_id == "randomVoice" {
                let mut col = div().flex().flex_col().gap_1();
                let mut ops_row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (op_key, lbl) in [
                    ("UserAmountOperation", "usersOp"),
                    ("spacesLeftOperation", "spacesOp"),
                    ("vcLimitOperation", "limitOp"),
                ] {
                    let cur = phoenix_darkcord::host().read().config().get_str("randomVoice", op_key, "<");
                    let cur_lbl = match cur.as_str() {
                        ">" => "Less than",
                        "==" => "Equal to",
                        _ => "More than",
                    };
                    ops_row = ops_row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-rv-{op_key}")),
                            format!("{lbl}: {cur_lbl}"),
                            BtnKind::Secondary,
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("randomVoice", op_key, "<");
                            let next = match cur.as_str() {
                                "<" => ">",
                                ">" => "==",
                                _ => "<",
                            };
                            h.config_mut().set_value("randomVoice", op_key, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                for (num_key, min_v, max_v, def_v) in [
                    ("UserAmount", 0usize, 15usize, 3usize),
                    ("spacesLeft", 0usize, 15usize, 3usize),
                    ("vcLimit", 1usize, 15usize, 5usize),
                ] {
                    let val = phoenix_darkcord::host().read().config().get_usize("randomVoice", num_key, def_v);
                    ops_row = ops_row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-rv-{num_key}")),
                            format!("{num_key}: {val}"),
                            BtnKind::Secondary,
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("randomVoice", num_key, def_v);
                            let next = if cur >= max_v { min_v } else { cur + 1 };
                            h.config_mut().set_value("randomVoice", num_key, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let mut bool_row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for k in [
                    "keybindEnabled",
                    "autoNavigate",
                    "autoCamera",
                    "autoStream",
                    "selfMute",
                    "selfDeafen",
                    "leaveEmpty",
                    "prioritizeFriends",
                    "avoidStages",
                    "avoidAfk",
                    "video",
                    "stream",
                    "mute",
                    "deafen",
                    "includeStates",
                    "avoidStates",
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("randomVoice", k, false);
                    bool_row = bool_row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-rv-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("randomVoice", k, false);
                            h.config_mut().set_value("randomVoice", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let servers = phoenix_darkcord::host().read().config().get_str("randomVoice", "Servers", "");
                let servers_lbl = if servers.trim().is_empty() { "(all)" } else { servers.as_str() };
                col = col.child(ops_row);
                col = col.child(bool_row);
                col = col.child(div().text_xs().text_color(text_muted).child(format!("Servers: {servers_lbl}")));
                panel = panel.child(col);
            } else if sel_id == "readAllNotificationsButton" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let on = phoenix_darkcord::host().read().config().get_bool("readAllNotificationsButton", "compact", false);
                row = row.child(
                    compact_btn(
                        "dc-cfg-ranb-compact",
                        format!("compact: {}", if on { "ON" } else { "OFF" }),
                        if on { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("readAllNotificationsButton", "compact", false);
                        h.config_mut().set_value("readAllNotificationsButton", "compact", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "recentDMSwitcher" {
                let mut col = div().flex().flex_col().gap_1();
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let style = phoenix_darkcord::host().read().config().get_str("recentDMSwitcher", "visualStyle", "overlay");
                row = row.child(
                    compact_btn("dc-cfg-rdms-style", format!("visualStyle: {style}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("recentDMSwitcher", "visualStyle", "overlay");
                            let next = match cur.as_str() {
                                "overlay" => "toast",
                                "toast" => "off",
                                _ => "overlay",
                            };
                            h.config_mut().set_value("recentDMSwitcher", "visualStyle", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let mode = phoenix_darkcord::host().read().config().get_str("recentDMSwitcher", "overlayMode", "row");
                row = row.child(
                    compact_btn("dc-cfg-rdms-mode", format!("overlayMode: {mode}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("recentDMSwitcher", "overlayMode", "row");
                            let next = if cur == "row" { "current" } else { "row" };
                            h.config_mut().set_value("recentDMSwitcher", "overlayMode", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let amt = phoenix_darkcord::host().read().config().get_usize("recentDMSwitcher", "amountOfUsers", 20);
                row = row.child(
                    compact_btn("dc-cfg-rdms-amt", format!("amountOfUsers: {amt}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("recentDMSwitcher", "amountOfUsers", 20);
                            let next = match cur {
                                10 => 20,
                                20 => 30,
                                30 => 40,
                                40 => 50,
                                _ => 10,
                            };
                            h.config_mut().set_value("recentDMSwitcher", "amountOfUsers", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let row_len = phoenix_darkcord::host().read().config().get_usize("recentDMSwitcher", "overlayRowLength", 5);
                row = row.child(
                    compact_btn("dc-cfg-rdms-rowlen", format!("overlayRowLength: {row_len}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("recentDMSwitcher", "overlayRowLength", 5);
                            let next = if cur >= 7 { 3 } else { cur + 1 };
                            h.config_mut().set_value("recentDMSwitcher", "overlayRowLength", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let toast_ms = phoenix_darkcord::host().read().config().get_usize("recentDMSwitcher", "toastDurationMs", 600);
                row = row.child(
                    compact_btn("dc-cfg-rdms-toastms", format!("toastDurationMs: {toast_ms}ms"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("recentDMSwitcher", "toastDurationMs", 600);
                            let next = match cur {
                                300 => 500,
                                500 => 600,
                                600 => 800,
                                800 => 1000,
                                1000 => 1500,
                                1500 => 2000,
                                _ => 300,
                            };
                            h.config_mut().set_value("recentDMSwitcher", "toastDurationMs", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let avatars = phoenix_darkcord::host().read().config().get_bool("recentDMSwitcher", "overlayShowAvatars", true);
                row = row.child(
                    compact_btn(
                        "dc-cfg-rdms-avatars",
                        format!("overlayShowAvatars: {}", if avatars { "ON" } else { "OFF" }),
                        if avatars { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("recentDMSwitcher", "overlayShowAvatars", true);
                        h.config_mut().set_value("recentDMSwitcher", "overlayShowAvatars", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                row = row.child(
                    compact_btn("dc-cfg-rdms-clear", "Clear RDMS History", BtnKind::CriticalSecondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            h.config_mut().set_value("recentDMSwitcher", "history", serde_json::json!([]));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                col = col.child(row);
                panel = panel.child(col);
            } else if sel_id == "relationshipNotifier" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("notices", false),
                    ("offlineRemovals", true),
                    ("friends", true),
                    ("friendRequestCancels", true),
                    ("servers", true),
                    ("groups", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("relationshipNotifier", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-rn-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("relationshipNotifier", k, def);
                            h.config_mut().set_value("relationshipNotifier", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "replaceGoogleSearch" {
                let mut col = div().flex().flex_col().gap_1();
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let eng = phoenix_darkcord::host().read().config().get_str("replaceGoogleSearch", "replacementEngine", "off");
                let eng_lbl = match eng.as_str() {
                    "off" => "Off",
                    "custom" => "Custom Engine",
                    other => other,
                };
                row = row.child(
                    compact_btn("dc-cfg-rgs-engine", format!("replacementEngine: {eng_lbl}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("replaceGoogleSearch", "replacementEngine", "off");
                            let engines = [
                                "off", "custom", "Google", "DuckDuckGo", "Brave", "Bing",
                                "Yahoo", "Yandex", "GitHub", "Reddit", "Wikipedia", "Startpage",
                            ];
                            let idx = engines.iter().position(|e| *e == cur.as_str()).unwrap_or(0);
                            let next = engines[(idx + 1) % engines.len()];
                            h.config_mut().set_value("replaceGoogleSearch", "replacementEngine", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let cname = phoenix_darkcord::host().read().config().get_str("replaceGoogleSearch", "customEngineName", "");
                let curl = phoenix_darkcord::host().read().config().get_str("replaceGoogleSearch", "customEngineURL", "");
                let cname_lbl = if cname.trim().is_empty() { "(unset)" } else { cname.as_str() };
                let curl_lbl = if curl.trim().is_empty() { "(unset)" } else { curl.as_str() };
                col = col.child(row);
                col = col.child(
                    div()
                        .text_xs()
                        .text_color(text_muted)
                        .child(format!("customEngineName: {cname_lbl} | customEngineURL: {curl_lbl}")),
                );
                panel = panel.child(col);
            } else if sel_id == "replyPingControl" {
                let mut col = div().flex().flex_col().gap_1();
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let on = phoenix_darkcord::host().read().config().get_bool("replyPingControl", "alwaysPingOnReply", false);
                row = row.child(
                    compact_btn(
                        "dc-cfg-rpc-always",
                        format!("alwaysPingOnReply: {}", if on { "ON" } else { "OFF" }),
                        if on { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("replyPingControl", "alwaysPingOnReply", false);
                        h.config_mut().set_value("replyPingControl", "alwaysPingOnReply", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                let wl = phoenix_darkcord::host().read().config().get_str("replyPingControl", "replyPingWhitelist", "");
                let bl = phoenix_darkcord::host().read().config().get_str("replyPingControl", "replyPingBlacklist", "");
                let wl_lbl = if wl.trim().is_empty() { "(none)" } else { wl.as_str() };
                let bl_lbl = if bl.trim().is_empty() { "(none)" } else { bl.as_str() };
                col = col.child(row);
                col = col.child(
                    div()
                        .text_xs()
                        .text_color(text_muted)
                        .child(format!("replyPingWhitelist: {wl_lbl} | replyPingBlacklist: {bl_lbl}")),
                );
                panel = panel.child(col);
            } else if sel_id == "reviewDB" {
                let mut col = div().flex().flex_col().gap_1();
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("notifyReviews", true),
                    ("showWarning", true),
                    ("hideTimestamps", false),
                    ("hideBlockedUsers", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("reviewDB", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-rdb-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("reviewDB", k, def);
                            h.config_mut().set_value("reviewDB", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                col = col.child(row);
                col = col.child(
                    div()
                        .text_xs()
                        .text_color(text_muted)
                        .child("Authorize with ReviewDB / Manage Blocked Users | Support: eWPBSbvznt"),
                );
                panel = panel.child(col);
            } else if sel_id == "richPresence" {
                let mut col = div().flex().flex_col().gap_1();
                let mut svc_row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("enabled", true),
                    ("abs_enabled", false),
                    ("tosu_enabled", false),
                    ("sfm_enabled", false),
                    ("jf_enabled", false),
                    ("lb_enabled", false),
                    ("gr_enabled", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("richPresence", k, def);
                    svc_row = svc_row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-rp-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("richPresence", k, def);
                            h.config_mut().set_value("richPresence", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let mut opt_row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("sfm_shareUsername", false),
                    ("sfm_shareSong", true),
                    ("sfm_hideWithSpotify", false),
                    ("sfm_hideWithExternalRPC", false),
                    ("sfm_useListeningStatus", true),
                    ("sfm_showLogo", true),
                    ("sfm_alwaysHideArt", false),
                    ("jf_showEpisodeName", false),
                    ("jf_showPausedState", true),
                    ("jf_privacyMode", false),
                    ("lb_shareUsername", false),
                    ("lb_shareSong", true),
                    ("lb_hideWithSpotify", true),
                    ("lb_hideWithActivity", false),
                    ("lb_useTimeBar", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("richPresence", k, def);
                    opt_row = opt_row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-rp-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("richPresence", k, def);
                            h.config_mut().set_value("richPresence", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let mut sel_row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let sfm_art = phoenix_darkcord::host().read().config().get_str("richPresence", "sfm_missingArt", "StatsFmLogo");
                sel_row = sel_row.child(
                    compact_btn("dc-cfg-rp-sfm-art", format!("sfm_missingArt: {sfm_art}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("richPresence", "sfm_missingArt", "StatsFmLogo");
                            let next = if cur == "StatsFmLogo" { "placeholder" } else { "StatsFmLogo" };
                            h.config_mut().set_value("richPresence", "sfm_missingArt", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let jf_name = phoenix_darkcord::host().read().config().get_str("richPresence", "jf_nameDisplay", "default");
                sel_row = sel_row.child(
                    compact_btn("dc-cfg-rp-jf-name", format!("jf_nameDisplay: {jf_name}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("richPresence", "jf_nameDisplay", "default");
                            let next = match cur.as_str() {
                                "default" => "full",
                                "full" => "custom",
                                _ => "default",
                            };
                            h.config_mut().set_value("richPresence", "jf_nameDisplay", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let jf_cov = phoenix_darkcord::host().read().config().get_str("richPresence", "jf_coverType", "series");
                sel_row = sel_row.child(
                    compact_btn("dc-cfg-rp-jf-cov", format!("jf_coverType: {jf_cov}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("richPresence", "jf_coverType", "series");
                            let next = if cur == "series" { "episode" } else { "series" };
                            h.config_mut().set_value("richPresence", "jf_coverType", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let jf_ep = phoenix_darkcord::host().read().config().get_str("richPresence", "jf_episodeFormat", "long");
                sel_row = sel_row.child(
                    compact_btn("dc-cfg-rp-jf-ep", format!("jf_episodeFormat: {jf_ep}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("richPresence", "jf_episodeFormat", "long");
                            let next = match cur.as_str() {
                                "long" => "short",
                                "short" => "fulltext",
                                _ => "long",
                            };
                            h.config_mut().set_value("richPresence", "jf_episodeFormat", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let jf_ov = phoenix_darkcord::host().read().config().get_str("richPresence", "jf_overrideType", "off");
                let jf_ov_lbl = match jf_ov.as_str() {
                    "0" => "Playing",
                    "1" => "Streaming",
                    "2" => "Listening",
                    "3" => "Watching",
                    _ => "Off",
                };
                sel_row = sel_row.child(
                    compact_btn("dc-cfg-rp-jf-ov", format!("jf_overrideType: {jf_ov_lbl}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("richPresence", "jf_overrideType", "off");
                            let next = match cur.as_str() {
                                "off" => "2",
                                "2" => "0",
                                "0" => "1",
                                "1" => "3",
                                _ => "off",
                            };
                            h.config_mut().set_value("richPresence", "jf_overrideType", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                col = col.child(svc_row);
                col = col.child(opt_row);
                col = col.child(sel_row);
                panel = panel.child(col);
            } else if sel_id == "roleColorEverywhere" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("chatMentions", true),
                    ("memberList", true),
                    ("voiceUsers", true),
                    ("reactorsList", true),
                    ("pollResults", true),
                    ("colorChatMessages", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("roleColorEverywhere", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-rce-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("roleColorEverywhere", k, def);
                            h.config_mut().set_value("roleColorEverywhere", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let sat = phoenix_darkcord::host().read().config().get_usize("roleColorEverywhere", "messageSaturation", 30);
                row = row.child(
                    compact_btn("dc-cfg-rce-sat", format!("messageSaturation: {sat}%"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("roleColorEverywhere", "messageSaturation", 30);
                            let next = if cur >= 100 { 0 } else { cur + 10 };
                            h.config_mut().set_value("roleColorEverywhere", "messageSaturation", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "rpcEditor" {
                let mut col = div().flex().flex_col().gap_1();
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let rules_raw = phoenix_darkcord::host().read().config().get_str("rpcEditor", "replacedAppIds", "[]");
                let rule_count = serde_json::from_str::<serde_json::Value>(&rules_raw)
                    .ok()
                    .and_then(|v| v.as_array().map(|a| a.len()))
                    .unwrap_or(0);
                row = row.child(
                    compact_btn("dc-cfg-rpced-add", "Add Empty Rule", BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("rpcEditor", "replacedAppIds", "[]");
                            let mut arr = serde_json::from_str::<Vec<serde_json::Value>>(&cur).unwrap_or_default();
                            arr.push(serde_json::json!({
                                "enabled": false,
                                "appId": "",
                                "newActivityType": 0,
                                "newName": ""
                            }));
                            h.config_mut().set_value("rpcEditor", "replacedAppIds", serde_json::json!(serde_json::Value::Array(arr).to_string()));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                row = row.child(
                    compact_btn("dc-cfg-rpced-clear", "Clear Rules", BtnKind::CriticalSecondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            h.config_mut().set_value("rpcEditor", "replacedAppIds", serde_json::json!("[]"));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                col = col.child(row);
                col = col.child(
                    div()
                        .text_xs()
                        .text_color(text_muted)
                        .child(format!("replacedAppIds rules: {rule_count} | Tokens: :name: :details: :state: :large_image: :large_text: :small_image: :small_text:")),
                );
                panel = panel.child(col);
            } else if sel_id == "rpcStats" {
                let mut col = div().flex().flex_col().gap_1();
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let disp = phoenix_darkcord::host().read().config().get_usize("rpcStats", "statDisplay", 0);
                let disp_lbl = match disp {
                    1 => "Messages Sent All Time",
                    2 => "Most Listened Album",
                    _ => "Messages Sent Today",
                };
                row = row.child(
                    compact_btn("dc-cfg-rpcs-disp", format!("statDisplay: {disp_lbl}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("rpcStats", "statDisplay", 0);
                            let next = (cur + 1) % 3;
                            h.config_mut().set_value("rpcStats", "statDisplay", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let cov = phoenix_darkcord::host().read().config().get_bool("rpcStats", "albumCoverImage", true);
                row = row.child(
                    compact_btn(
                        "dc-cfg-rpcs-cov",
                        format!("albumCoverImage: {}", if cov { "ON" } else { "OFF" }),
                        if cov { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("rpcStats", "albumCoverImage", true);
                        h.config_mut().set_value("rpcStats", "albumCoverImage", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                let title = phoenix_darkcord::host().read().config().get_str("rpcStats", "RPCTitle", "RPCStats");
                let asset = phoenix_darkcord::host().read().config().get_str("rpcStats", "assetURL", "");
                let lfm_user = phoenix_darkcord::host().read().config().get_str("rpcStats", "lastFMUsername", "");
                let asset_lbl = if asset.trim().is_empty() { "(avatar)" } else { asset.as_str() };
                let lfm_lbl = if lfm_user.trim().is_empty() { "(unset)" } else { lfm_user.as_str() };
                col = col.child(row);
                col = col.child(
                    div()
                        .text_xs()
                        .text_color(text_muted)
                        .child(format!("RPCTitle: {title} | assetURL: {asset_lbl} | lastFMUsername: {lfm_lbl}")),
                );
                panel = panel.child(col);
            } else if sel_id == "saveFavoriteGIFs" {
                let mut col = div().flex().flex_col().gap_1();
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let on = phoenix_darkcord::host().read().config().get_bool("saveFavoriteGIFs", "showToolboxButton", true);
                row = row.child(
                    compact_btn(
                        "dc-cfg-sfg-tb",
                        format!("showToolboxButton: {}", if on { "ON" } else { "OFF" }),
                        if on { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("saveFavoriteGIFs", "showToolboxButton", true);
                        h.config_mut().set_value("saveFavoriteGIFs", "showToolboxButton", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                col = col.child(row);
                col = col.child(div().text_xs().text_color(text_muted).child("Commands: /savegifs, /saveworkinggifs"));
                panel = panel.child(col);
            } else if sel_id == "scheduledMessages" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let max_pm = phoenix_darkcord::host().read().config().get_usize("scheduledMessages", "maxMessagesPerMinute", 3);
                row = row.child(
                    compact_btn("dc-cfg-sm-max", format!("maxMessagesPerMinute: {max_pm}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("scheduledMessages", "maxMessagesPerMinute", 3);
                            let next = if cur >= 5 { 1 } else { cur + 1 };
                            h.config_mut().set_value("scheduledMessages", "maxMessagesPerMinute", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let interval = phoenix_darkcord::host().read().config().get_usize("scheduledMessages", "checkIntervalSeconds", 10);
                row = row.child(
                    compact_btn("dc-cfg-sm-int", format!("checkIntervalSeconds: {interval}s"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("scheduledMessages", "checkIntervalSeconds", 10);
                            let next = match cur {
                                5 => 10,
                                10 => 15,
                                15 => 30,
                                30 => 60,
                                _ => 5,
                            };
                            h.config_mut().set_value("scheduledMessages", "checkIntervalSeconds", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                for k in ["showNotifications", "showPhantomMessages"] {
                    let on = phoenix_darkcord::host().read().config().get_bool("scheduledMessages", k, true);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-sm-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("scheduledMessages", k, true);
                            h.config_mut().set_value("scheduledMessages", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "secretRingTone" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let on = phoenix_darkcord::host().read().config().get_bool("secretRingTone", "onlySnow", false);
                row = row.child(
                    compact_btn(
                        "dc-cfg-srt-snow",
                        format!("onlySnow: {}", if on { "ON" } else { "OFF" }),
                        if on { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("secretRingTone", "onlySnow", false);
                        h.config_mut().set_value("secretRingTone", "onlySnow", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "sedEnhanced" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let on = phoenix_darkcord::host().read().config().get_bool("sedEnhanced", "regexByDefault", false);
                row = row.child(
                    compact_btn(
                        "dc-cfg-sed-regex",
                        format!("regexByDefault: {}", if on { "ON" } else { "OFF" }),
                        if on { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("sedEnhanced", "regexByDefault", false);
                        h.config_mut().set_value("sedEnhanced", "regexByDefault", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "seeSummaries" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let days = phoenix_darkcord::host().read().config().get_usize("seeSummaries", "summaryExpiryThresholdDays", 3);
                row = row.child(
                    compact_btn("dc-cfg-sum-days", format!("summaryExpiryThresholdDays: {days}d"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("seeSummaries", "summaryExpiryThresholdDays", 3);
                            let next = match cur {
                                1 => 3,
                                3 => 5,
                                5 => 7,
                                7 => 10,
                                10 => 15,
                                15 => 20,
                                20 => 25,
                                25 => 30,
                                _ => 1,
                            };
                            h.config_mut().set_value("seeSummaries", "summaryExpiryThresholdDays", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "sekaiStickers" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let on = phoenix_darkcord::host().read().config().get_bool("sekaiStickers", "AutoCloseModal", true);
                row = row.child(
                    compact_btn(
                        "dc-cfg-sekai-close",
                        format!("AutoCloseModal: {}", if on { "ON" } else { "OFF" }),
                        if on { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("sekaiStickers", "AutoCloseModal", true);
                        h.config_mut().set_value("sekaiStickers", "AutoCloseModal", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "serverInfo" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let sort = phoenix_darkcord::host().read().config().get_str("serverInfo", "sorting", "displayname");
                let sort_lbl = match sort.as_str() {
                    "username" => "Username",
                    "none" => "Dont Sort",
                    _ => "Display Name",
                };
                row = row.child(
                    compact_btn("dc-cfg-si-sort", format!("sorting: {sort_lbl}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("serverInfo", "sorting", "displayname");
                            let next = match cur.as_str() {
                                "displayname" => "username",
                                "username" => "none",
                                _ => "displayname",
                            };
                            h.config_mut().set_value("serverInfo", "sorting", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "serverListIndicators" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let mode = phoenix_darkcord::host().read().config().get_usize("serverListIndicators", "mode", 2);
                let mode_lbl = match mode {
                    1 => "Servers Only",
                    3 => "Friends + Servers",
                    _ => "Online Friends Only",
                };
                row = row.child(
                    compact_btn("dc-cfg-sli-mode", format!("mode: {mode_lbl}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("serverListIndicators", "mode", 2);
                            let next = match cur {
                                2 => 1,
                                1 => 3,
                                _ => 2,
                            };
                            h.config_mut().set_value("serverListIndicators", "mode", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let compact = phoenix_darkcord::host().read().config().get_bool("serverListIndicators", "useCompact", false);
                row = row.child(
                    compact_btn(
                        "dc-cfg-sli-compact",
                        format!("useCompact: {}", if compact { "ON" } else { "OFF" }),
                        if compact { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("serverListIndicators", "useCompact", false);
                        h.config_mut().set_value("serverListIndicators", "useCompact", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "shikiCodeblocks.desktop" {
                let mut col = div().flex().flex_col().gap_1();
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let hljs = phoenix_darkcord::host().read().config().get_str("shikiCodeblocks.desktop", "tryHljs", "SECONDARY");
                row = row.child(
                    compact_btn("dc-cfg-shiki-hljs", format!("tryHljs: {hljs}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("shikiCodeblocks.desktop", "tryHljs", "SECONDARY");
                            let next = match cur.as_str() {
                                "NEVER" => "SECONDARY",
                                "SECONDARY" => "PRIMARY",
                                "PRIMARY" => "ALWAYS",
                                _ => "NEVER",
                            };
                            h.config_mut().set_value("shikiCodeblocks.desktop", "tryHljs", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let devicon = phoenix_darkcord::host().read().config().get_str("shikiCodeblocks.desktop", "useDevIcon", "GREYSCALE");
                row = row.child(
                    compact_btn("dc-cfg-shiki-icon", format!("useDevIcon: {devicon}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("shikiCodeblocks.desktop", "useDevIcon", "GREYSCALE");
                            let next = match cur.as_str() {
                                "DISABLED" => "GREYSCALE",
                                "GREYSCALE" => "COLOR",
                                _ => "DISABLED",
                            };
                            h.config_mut().set_value("shikiCodeblocks.desktop", "useDevIcon", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let op = phoenix_darkcord::host().read().config().get_usize("shikiCodeblocks.desktop", "bgOpacity", 100);
                row = row.child(
                    compact_btn("dc-cfg-shiki-op", format!("bgOpacity: {op}%"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("shikiCodeblocks.desktop", "bgOpacity", 100);
                            let next = if cur >= 100 { 0 } else { cur + 20 };
                            h.config_mut().set_value("shikiCodeblocks.desktop", "bgOpacity", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let theme_val = phoenix_darkcord::host().read().config().get_str("shikiCodeblocks.desktop", "theme", "DarkPlus");
                let custom = phoenix_darkcord::host().read().config().get_str("shikiCodeblocks.desktop", "customTheme", "");
                let custom_lbl = if custom.trim().is_empty() { "(none)" } else { custom.as_str() };
                col = col.child(row);
                col = col.child(
                    div()
                        .text_xs()
                        .text_color(text_muted)
                        .child(format!("theme: {theme_val} | customTheme: {custom_lbl}")),
                );
                panel = panel.child(col);
            } else if sel_id == "showAllMessageButtons" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for k in ["noShiftDelete", "noShiftPin"] {
                    let on = phoenix_darkcord::host().read().config().get_bool("showAllMessageButtons", k, true);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-samb-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("showAllMessageButtons", k, true);
                            h.config_mut().set_value("showAllMessageButtons", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "showBadgesInChat" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for k in [
                    "showEquicordDonor",
                    "showEquicordContributor",
                    "showVencordDonor",
                    "showVencordContributor",
                    "showDiscordProfile",
                    "showDiscordNitro",
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("showBadgesInChat", k, true);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-sbic-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("showBadgesInChat", k, true);
                            h.config_mut().set_value("showBadgesInChat", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "showConnections" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let sz = phoenix_darkcord::host().read().config().get_usize("showConnections", "iconSize", 32);
                row = row.child(
                    compact_btn("dc-cfg-sc-size", format!("iconSize: {sz}px"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("showConnections", "iconSize", 32);
                            let next = match cur {
                                16 => 24,
                                24 => 32,
                                32 => 40,
                                40 => 48,
                                _ => 16,
                            };
                            h.config_mut().set_value("showConnections", "iconSize", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let sp = phoenix_darkcord::host().read().config().get_usize("showConnections", "iconSpacing", 1);
                let sp_lbl = match sp {
                    0 => "Compact",
                    2 => "Roomy",
                    _ => "Cozy",
                };
                row = row.child(
                    compact_btn("dc-cfg-sc-space", format!("iconSpacing: {sp_lbl}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("showConnections", "iconSpacing", 1);
                            let next = (cur + 1) % 3;
                            h.config_mut().set_value("showConnections", "iconSpacing", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "showMeYourName" {
                let mut col = div().flex().flex_col().gap_1();
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("messages", true),
                    ("replies", true),
                    ("mentions", true),
                    ("typingIndicator", true),
                    ("memberList", true),
                    ("profilePopout", true),
                    ("voiceChannels", true),
                    ("reactions", true),
                    ("discriminators", true),
                    ("hideDefaultAtSign", false),
                    ("truncateAllNamesWithStreamerMode", true),
                    ("removeDuplicates", true),
                    ("ignoreFonts", false),
                    ("ignoreGradients", true),
                    ("animateGradients", false),
                    ("friendNameOnlyInDirectMessages", false),
                    ("customNameOnlyInDirectMessages", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("showMeYourName", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-smyn-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("showMeYourName", k, def);
                            h.config_mut().set_value("showMeYourName", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let sep = phoenix_darkcord::host().read().config().get_str("showMeYourName", "nameSeparator", " ");
                col = col.child(row);
                col = col.child(div().text_xs().text_color(text_muted).child(format!("nameSeparator: {:?}", sep)));
                panel = panel.child(col);
            } else if sel_id == "showRolesInChat" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [("showBots", false), ("useRoleColor", true)] {
                    let on = phoenix_darkcord::host().read().config().get_bool("showRolesInChat", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-sric-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("showRolesInChat", k, def);
                            h.config_mut().set_value("showRolesInChat", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "showTimeoutDuration" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let ds = phoenix_darkcord::host().read().config().get_str("showTimeoutDuration", "displayStyle", "ssalggnikool");
                let ds_lbl = if ds == "tooltip" { "In Tooltip" } else { "Next to Icon" };
                row = row.child(
                    compact_btn("dc-cfg-std-style", format!("displayStyle: {ds_lbl}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("showTimeoutDuration", "displayStyle", "ssalggnikool");
                            let next = if cur == "tooltip" { "ssalggnikool" } else { "tooltip" };
                            h.config_mut().set_value("showTimeoutDuration", "displayStyle", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "sidebarChat" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for k in ["persistSidebar", "persistPopoutWindows", "popoutAlwaysOnTop"] {
                    let on = phoenix_darkcord::host().read().config().get_bool("sidebarChat", k, true);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-sbc-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("sidebarChat", k, true);
                            h.config_mut().set_value("sidebarChat", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "snowfall" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let kind = phoenix_darkcord::host().read().config().get_str("snowfall", "typeOfSnow", "text");
                row = row.child(
                    compact_btn("dc-cfg-snow-type", format!("typeOfSnow: {kind}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("snowfall", "typeOfSnow", "text");
                            let next = match cur.as_str() {
                                "solid" => "text",
                                "text" => "image",
                                _ => "solid",
                            };
                            h.config_mut().set_value("snowfall", "typeOfSnow", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let sz = phoenix_darkcord::host().read().config().get_usize("snowfall", "maxSize", 30);
                row = row.child(
                    compact_btn("dc-cfg-snow-size", format!("maxSize: {sz}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("snowfall", "maxSize", 30);
                            let next = match cur { 10 => 20, 20 => 30, 30 => 40, 40 => 50, _ => 10 };
                            h.config_mut().set_value("snowfall", "maxSize", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let spd = phoenix_darkcord::host().read().config().get_usize("snowfall", "speed", 50);
                row = row.child(
                    compact_btn("dc-cfg-snow-speed", format!("speed: {spd}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("snowfall", "speed", 50);
                            let next = match cur { 50 => 100, 100 => 200, 200 => 300, 300 => 400, 400 => 500, _ => 50 };
                            h.config_mut().set_value("snowfall", "speed", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let fps = phoenix_darkcord::host().read().config().get_usize("snowfall", "flakesPerSecond", 5);
                row = row.child(
                    compact_btn("dc-cfg-snow-fps", format!("flakesPerSecond: {fps}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("snowfall", "flakesPerSecond", 5);
                            let next = match cur { 1 => 5, 5 => 10, 10 => 20, 20 => 40, 40 => 60, _ => 1 };
                            h.config_mut().set_value("snowfall", "flakesPerSecond", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "songSpotlight.desktop" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let col_on = phoenix_darkcord::host().read().config().get_bool("songSpotlight.desktop", "collapseSongList", false);
                row = row.child(
                    compact_btn(
                        "dc-cfg-ss-collapse",
                        format!("collapseSongList: {}", if col_on { "ON" } else { "OFF" }),
                        if col_on { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("songSpotlight.desktop", "collapseSongList", false);
                        h.config_mut().set_value("songSpotlight.desktop", "collapseSongList", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                let lim = phoenix_darkcord::host().read().config().get_usize("songSpotlight.desktop", "profileSongsLimit", 3);
                row = row.child(
                    compact_btn("dc-cfg-ss-limit", format!("profileSongsLimit: {lim}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("songSpotlight.desktop", "profileSongsLimit", 3);
                            let next = if cur >= 3 { 1 } else { cur + 1 };
                            h.config_mut().set_value("songSpotlight.desktop", "profileSongsLimit", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let vol = phoenix_darkcord::host().read().config().get_usize("songSpotlight.desktop", "previewVolume", 100);
                row = row.child(
                    compact_btn("dc-cfg-ss-vol", format!("previewVolume: {vol}%"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("songSpotlight.desktop", "previewVolume", 100);
                            let next = match cur { 0 => 25, 25 => 50, 50 => 100, _ => 0 };
                            h.config_mut().set_value("songSpotlight.desktop", "previewVolume", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "sortFriendRequests" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let on = phoenix_darkcord::host().read().config().get_bool("sortFriendRequests", "showDates", false);
                row = row.child(
                    compact_btn(
                        "dc-cfg-sfr-dates",
                        format!("showDates: {}", if on { "ON" } else { "OFF" }),
                        if on { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("sortFriendRequests", "showDates", false);
                        h.config_mut().set_value("sortFriendRequests", "showDates", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "spotifyActivityToggle" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let loc = phoenix_darkcord::host().read().config().get_str("spotifyActivityToggle", "location", "PANEL");
                let loc_lbl = if loc == "TOOLBOX" { "Toolbox" } else { "User Area Panel" };
                row = row.child(
                    compact_btn("dc-cfg-sat-loc", format!("location: {loc_lbl}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("spotifyActivityToggle", "location", "PANEL");
                            let next = if cur == "TOOLBOX" { "PANEL" } else { "TOOLBOX" };
                            h.config_mut().set_value("spotifyActivityToggle", "location", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "statusPresets" {
                let mut col = div().flex().flex_col().gap_1();
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let raw = phoenix_darkcord::host().read().config().get_str("statusPresets", "StatusPresets", "{}");
                let count = serde_json::from_str::<serde_json::Value>(&raw)
                    .ok()
                    .and_then(|v| v.as_object().map(|m| m.len()))
                    .unwrap_or(0);
                row = row.child(
                    compact_btn("dc-cfg-sp-clear", "Clear Presets", BtnKind::CriticalSecondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            h.config_mut().set_value("statusPresets", "StatusPresets", serde_json::json!("{}"));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                col = col.child(row);
                col = col.child(div().text_xs().text_color(text_muted).child(format!("Saved StatusPresets: {count}")));
                panel = panel.child(col);
            } else if sel_id == "steamStatusSync" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("onlineStatus", "online"),
                    ("idleStatus", "away"),
                    ("dndStatus", "none"),
                    ("invisibleStatus", "invisible"),
                ] {
                    let cur = phoenix_darkcord::host().read().config().get_str("steamStatusSync", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-sss-{k}")),
                            format!("{k}: {cur}"),
                            BtnKind::Secondary,
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("steamStatusSync", k, def);
                            let next = match cur.as_str() {
                                "online" => "away",
                                "away" => "invisible",
                                "invisible" => "offline",
                                "offline" => "none",
                                _ => "online",
                            };
                            h.config_mut().set_value("steamStatusSync", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let inv = phoenix_darkcord::host().read().config().get_bool("steamStatusSync", "goInvisibleIfActivityIsHidden", false);
                row = row.child(
                    compact_btn(
                        "dc-cfg-sss-inv",
                        format!("goInvisibleIfActivityIsHidden: {}", if inv { "ON" } else { "OFF" }),
                        if inv { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("steamStatusSync", "goInvisibleIfActivityIsHidden", false);
                        h.config_mut().set_value("steamStatusSync", "goInvisibleIfActivityIsHidden", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "stickerBlocker" {
                let mut col = div().flex().flex_col().gap_1();
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [("showGif", true), ("showMessage", false), ("showButton", true)] {
                    let on = phoenix_darkcord::host().read().config().get_bool("stickerBlocker", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-sb-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("stickerBlocker", k, def);
                            h.config_mut().set_value("stickerBlocker", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                row = row.child(
                    compact_btn("dc-cfg-stkb-clear", "Clear Blocked", BtnKind::CriticalSecondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            h.config_mut().set_value("stickerBlocker", "blockedStickers", serde_json::json!(""));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let blocked = phoenix_darkcord::host().read().config().get_str("stickerBlocker", "blockedStickers", "");
                let blk_lbl = if blocked.trim().is_empty() { "(none)" } else { blocked.as_str() };
                col = col.child(row);
                col = col.child(div().text_xs().text_color(text_muted).child(format!("blockedStickers: {blk_lbl}")));
                panel = panel.child(col);
            } else if sel_id == "streamingCodecDisabler" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for k in [
                    "disableAv1Codec",
                    "disableH265Codec",
                    "disableH264Codec",
                    "disableVP8Codec",
                    "disableVP9Codec",
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("streamingCodecDisabler", k, false);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-scd-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("streamingCodecDisabler", k, false);
                            h.config_mut().set_value("streamingCodecDisabler", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "superReactionTweaks" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("superReactByDefault", true),
                    ("unlimitedSuperReactionPlaying", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("superReactionTweaks", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-srtw-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("superReactionTweaks", k, def);
                            h.config_mut().set_value("superReactionTweaks", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let lim = phoenix_darkcord::host().read().config().get_usize("superReactionTweaks", "superReactionPlayingLimit", 20);
                row = row.child(
                    compact_btn("dc-cfg-srtw-lim", format!("superReactionPlayingLimit: {lim}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("superReactionTweaks", "superReactionPlayingLimit", 20);
                            let next = match cur { 0 => 5, 5 => 10, 10 => 20, 20 => 40, 40 => 60, 60 => 80, 80 => 100, _ => 0 };
                            h.config_mut().set_value("superReactionTweaks", "superReactionPlayingLimit", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "tiktokTTS" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let vol = phoenix_darkcord::host().read().config().get_usize("tiktokTTS", "volume", 50);
                row = row.child(
                    compact_btn("dc-cfg-ttts-vol", format!("volume: {vol}%"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("tiktokTTS", "volume", 50);
                            let next = if cur >= 100 { 0 } else { cur + 25 };
                            h.config_mut().set_value("tiktokTTS", "volume", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "timezones" {
                let mut col = div().flex().flex_col().gap_1();
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("Show Own Timezone", true),
                    ("24h Time", false),
                    ("showTimezoneInfo", true),
                    ("showMessageHeaderTime", true),
                    ("showProfileTime", true),
                    ("useDatabase", true),
                    ("preferDatabaseOverLocal", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("timezones", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-tz-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("timezones", k, def);
                            h.config_mut().set_value("timezones", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                row = row.child(
                    compact_btn("dc-cfg-tz-reset", "Reset Database Timezone", BtnKind::CriticalSecondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            h.config_mut().set_value("timezones", "askedTimezone", serde_json::json!(false));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let db_url = phoenix_darkcord::host().read().config().get_str("timezones", "databaseUrl", "https://timezone.creations.works");
                col = col.child(row);
                col = col.child(div().text_xs().text_color(text_muted).child(format!("databaseUrl: {db_url}")));
                panel = panel.child(col);
            } else if sel_id == "toastNotifications" {
                let mut col = div().flex().flex_col().gap_1();
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let pos = phoenix_darkcord::host().read().config().get_str("toastNotifications", "position", "bottom-left");
                row = row.child(
                    compact_btn("dc-cfg-tn-pos", format!("position: {pos}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("toastNotifications", "position", "bottom-left");
                            let next = match cur.as_str() {
                                "bottom-left" => "top-left",
                                "top-left" => "top-right",
                                "top-right" => "bottom-right",
                                _ => "bottom-left",
                            };
                            h.config_mut().set_value("toastNotifications", "position", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let timeout = phoenix_darkcord::host().read().config().get_usize("toastNotifications", "timeout", 5);
                row = row.child(
                    compact_btn("dc-cfg-tn-timeout", format!("timeout: {timeout}s"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("toastNotifications", "timeout", 5);
                            let next = if cur >= 15 { 1 } else { cur + 1 };
                            h.config_mut().set_value("toastNotifications", "timeout", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let opacity = phoenix_darkcord::host().read().config().get_usize("toastNotifications", "opacity", 100);
                row = row.child(
                    compact_btn("dc-cfg-tn-op", format!("opacity: {opacity}%"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("toastNotifications", "opacity", 100);
                            let next = if cur >= 100 { 10 } else { cur + 10 };
                            h.config_mut().set_value("toastNotifications", "opacity", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let max_n = phoenix_darkcord::host().read().config().get_usize("toastNotifications", "maxNotifications", 3);
                row = row.child(
                    compact_btn("dc-cfg-tn-max", format!("maxNotifications: {max_n}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("toastNotifications", "maxNotifications", 3);
                            let next = if cur >= 5 { 1 } else { cur + 1 };
                            h.config_mut().set_value("toastNotifications", "maxNotifications", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                for (k, def) in [
                    ("disableInStreamerMode", true),
                    ("respectDoNotDisturb", false),
                    ("directMessages", true),
                    ("groupMessages", true),
                    ("friendServerNotifications", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("toastNotifications", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-tn-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("toastNotifications", k, def);
                            h.config_mut().set_value("toastNotifications", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let ign = phoenix_darkcord::host().read().config().get_str("toastNotifications", "ignoreUsers", "");
                let nfy = phoenix_darkcord::host().read().config().get_str("toastNotifications", "notifyFor", "");
                let ign_lbl = if ign.trim().is_empty() { "(none)" } else { ign.as_str() };
                let nfy_lbl = if nfy.trim().is_empty() { "(none)" } else { nfy.as_str() };
                col = col.child(row);
                col = col.child(
                    div()
                        .text_xs()
                        .text_color(text_muted)
                        .child(format!("ignoreUsers: {ign_lbl} | notifyFor: {nfy_lbl}")),
                );
                panel = panel.child(col);
            } else if sel_id == "toggleVideoBind" {
                let mut col = div().flex().flex_col().gap_1();
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [("reqCtrl", true), ("reqShift", true), ("reqAlt", false)] {
                    let on = phoenix_darkcord::host().read().config().get_bool("toggleVideoBind", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-tvb-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("toggleVideoBind", k, def);
                            h.config_mut().set_value("toggleVideoBind", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let kb = phoenix_darkcord::host().read().config().get_str("toggleVideoBind", "keyBind", "KeyX");
                col = col.child(row);
                col = col.child(div().text_xs().text_color(text_muted).child(format!("keyBind: {kb}")));
                panel = panel.child(col);
            } else if sel_id == "toneIndicators" {
                let mut col = div().flex().flex_col().gap_1();
                let pref = phoenix_darkcord::host().read().config().get_str("toneIndicators", "prefix", "/");
                let custom = phoenix_darkcord::host().read().config().get_str("toneIndicators", "customIndicators", "");
                let custom_lbl = if custom.trim().is_empty() { "(none)" } else { custom.as_str() };
                col = col.child(
                    div()
                        .text_xs()
                        .text_color(text_muted)
                        .child(format!("prefix: {pref} | customIndicators: {custom_lbl}")),
                );
                panel = panel.child(col);
            } else if sel_id == "translatePlus" {
                let mut col = div().flex().flex_col().gap_1();
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for k in ["toki", "sitelen", "shavian"] {
                    let on = phoenix_darkcord::host().read().config().get_bool("translatePlus", k, true);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-tp-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("translatePlus", k, true);
                            h.config_mut().set_value("translatePlus", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let target = phoenix_darkcord::host().read().config().get_str("translatePlus", "target", "en");
                col = col.child(row);
                col = col.child(div().text_xs().text_color(text_muted).child(format!("target: {target}")));
                panel = panel.child(col);
            } else if sel_id == "typingIndicator" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("includeCurrentChannel", true),
                    ("includeMutedChannels", false),
                    ("includeIgnoredUsers", false),
                    ("includeBlockedUsers", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("typingIndicator", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-ti-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("typingIndicator", k, def);
                            h.config_mut().set_value("typingIndicator", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let mode = phoenix_darkcord::host().read().config().get_usize("typingIndicator", "indicatorMode", 3);
                let mode_lbl = match mode {
                    1 => "Dots",
                    2 => "Avatars",
                    _ => "Avatars + Dots",
                };
                row = row.child(
                    compact_btn("dc-cfg-ti-mode", format!("indicatorMode: {mode_lbl}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("typingIndicator", "indicatorMode", 3);
                            let next = match cur { 3 => 1, 1 => 2, _ => 3 };
                            h.config_mut().set_value("typingIndicator", "indicatorMode", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "typingTweaks" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("showAvatars", true),
                    ("showRoleColors", true),
                    ("alternativeFormatting", true),
                    ("amITyping", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("typingTweaks", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-ttw-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("typingTweaks", k, def);
                            h.config_mut().set_value("typingTweaks", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "unitConverter" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let u = phoenix_darkcord::host().read().config().get_str("unitConverter", "myUnits", "imperial");
                let u_lbl = if u == "metric" { "Metric" } else { "Imperial" };
                row = row.child(
                    compact_btn("dc-cfg-uc-units", format!("myUnits: {u_lbl}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("unitConverter", "myUnits", "imperial");
                            let next = if cur == "metric" { "imperial" } else { "metric" };
                            h.config_mut().set_value("unitConverter", "myUnits", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "universalMention" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for k in ["globalMention", "onlyDMUsers"] {
                    let on = phoenix_darkcord::host().read().config().get_bool("universalMention", k, false);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-um-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("universalMention", k, false);
                            h.config_mut().set_value("universalMention", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "unlockedAvatarZoom" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let z = phoenix_darkcord::host().read().config().get_usize("unlockedAvatarZoom", "zoomMultiplier", 4);
                row = row.child(
                    compact_btn("dc-cfg-uaz-zoom", format!("zoomMultiplier: {z}x"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("unlockedAvatarZoom", "zoomMultiplier", 4);
                            let next = if cur >= 16 { 2 } else { cur + 1 };
                            h.config_mut().set_value("unlockedAvatarZoom", "zoomMultiplier", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "unreadBadgeCount" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for k in ["showOnMutedChannels", "notificationCountLimit"] {
                    let on = phoenix_darkcord::host().read().config().get_bool("unreadBadgeCount", k, false);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-ubc-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("unreadBadgeCount", k, false);
                            h.config_mut().set_value("unreadBadgeCount", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "urlHighlighter" {
                let mut col = div().flex().flex_col().gap_1();
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for k in ["boldUrls", "highlightEmbeds"] {
                    let on = phoenix_darkcord::host().read().config().get_bool("urlHighlighter", k, false);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-uh-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("urlHighlighter", k, false);
                            h.config_mut().set_value("urlHighlighter", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let raw = phoenix_darkcord::host().read().config().get_str("urlHighlighter", "patterns", "[]");
                let count = serde_json::from_str::<serde_json::Value>(&raw)
                    .ok()
                    .and_then(|v| v.as_array().map(|a| a.len()))
                    .unwrap_or(0);
                row = row.child(
                    compact_btn("dc-cfg-uh-clear", "Clear Patterns", BtnKind::CriticalSecondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            h.config_mut().set_value("urlHighlighter", "patterns", serde_json::json!("[]"));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                col = col.child(row);
                col = col.child(div().text_xs().text_color(text_muted).child(format!("patterns: {count}")));
                panel = panel.child(col);
            } else if sel_id == "userpfp" {
                let mut col = div().flex().flex_col().gap_1();
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let ov = phoenix_darkcord::host().read().config().get_bool("userpfp", "overrideServerAvatars", true);
                row = row.child(
                    compact_btn(
                        "dc-cfg-upfp-ov",
                        format!("overrideServerAvatars: {}", if ov { "ON" } else { "OFF" }),
                        if ov { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("userpfp", "overrideServerAvatars", true);
                        h.config_mut().set_value("userpfp", "overrideServerAvatars", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                let pn = phoenix_darkcord::host().read().config().get_bool("userpfp", "preferNitro", true);
                row = row.child(
                    compact_btn(
                        "dc-cfg-upfp-nitro",
                        format!("preferNitro: {}", if pn { "Nitro" } else { "UserPFP" }),
                        if pn { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("userpfp", "preferNitro", true);
                        h.config_mut().set_value("userpfp", "preferNitro", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                let db = phoenix_darkcord::host().read().config().get_str("userpfp", "databaseSource", "https://userpfp.github.io/UserPFP/source/data.json");
                col = col.child(row);
                col = col.child(div().text_xs().text_color(text_muted).child(format!("databaseSource: {db}")));
                panel = panel.child(col);
            } else if sel_id == "usrbg" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let nf = phoenix_darkcord::host().read().config().get_bool("usrbg", "nitroFirst", true);
                row = row.child(
                    compact_btn(
                        "dc-cfg-usrbg-nf",
                        format!("nitroFirst: {}", if nf { "Nitro Banner" } else { "USRBG Banner" }),
                        if nf { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("usrbg", "nitroFirst", true);
                        h.config_mut().set_value("usrbg", "nitroFirst", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                let vb = phoenix_darkcord::host().read().config().get_bool("usrbg", "voiceBackground", true);
                row = row.child(
                    compact_btn(
                        "dc-cfg-usrbg-vb",
                        format!("voiceBackground: {}", if vb { "ON" } else { "OFF" }),
                        if vb { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("usrbg", "voiceBackground", true);
                        h.config_mut().set_value("usrbg", "voiceBackground", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "vcNarratorCustom" {
                let mut col = div().flex().flex_col().gap_1();
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let vol = phoenix_darkcord::host().read().config().get_usize("vcNarratorCustom", "volume", 100);
                row = row.child(
                    compact_btn("dc-cfg-vcnc-vol", format!("volume: {vol}%"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("vcNarratorCustom", "volume", 100);
                            let next = if cur >= 100 { 0 } else { cur + 25 };
                            h.config_mut().set_value("vcNarratorCustom", "volume", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let cd = phoenix_darkcord::host().read().config().get_usize("vcNarratorCustom", "stateChangeCooldownMs", 1500);
                row = row.child(
                    compact_btn("dc-cfg-vcnc-cd", format!("stateChangeCooldownMs: {cd}ms"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("vcNarratorCustom", "stateChangeCooldownMs", 1500);
                            let next = match cur { 0 => 250, 250 => 500, 500 => 1000, 1000 => 1500, 1500 => 2500, 2500 => 5000, 5000 => 10000, _ => 0 };
                            h.config_mut().set_value("vcNarratorCustom", "stateChangeCooldownMs", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                for k in [
                    "sayOwnName",
                    "ignoreSelf",
                    "latinOnly",
                    "announceOthersMute",
                    "announceOthersDeafen",
                    "announceOthersStream",
                    "announceSelfStream",
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("vcNarratorCustom", k, false);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-vcnc-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("vcNarratorCustom", k, false);
                            h.config_mut().set_value("vcNarratorCustom", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let voice = phoenix_darkcord::host().read().config().get_str("vcNarratorCustom", "customVoice", "en_us_001");
                col = col.child(row);
                col = col.child(div().text_xs().text_color(text_muted).child(format!("customVoice: {voice}")));
                panel = panel.child(col);
            } else if sel_id == "vcPanelSettings" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("uncollapseSettingsByDefault", false),
                    ("outputVolume", true),
                    ("inputVolume", true),
                    ("outputDevice", true),
                    ("inputDevice", true),
                    ("camera", false),
                    ("showOutputVolumeHeader", true),
                    ("showInputVolumeHeader", true),
                    ("showOutputDeviceHeader", false),
                    ("showInputDeviceHeader", false),
                    ("showVideoDeviceHeader", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("vcPanelSettings", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-vcps-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("vcPanelSettings", k, def);
                            h.config_mut().set_value("vcPanelSettings", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "viewRaw" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let cm = phoenix_darkcord::host().read().config().get_str("viewRaw", "clickMethod", "Left");
                row = row.child(
                    compact_btn("dc-cfg-vr-click", format!("clickMethod: {cm}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("viewRaw", "clickMethod", "Left");
                            let next = if cur == "Right" { "Left" } else { "Right" };
                            h.config_mut().set_value("viewRaw", "clickMethod", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let ctx_on = phoenix_darkcord::host().read().config().get_bool("viewRaw", "messageContextMenu", false);
                row = row.child(
                    compact_btn(
                        "dc-cfg-vr-ctx",
                        format!("messageContextMenu: {}", if ctx_on { "ON" } else { "OFF" }),
                        if ctx_on { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("viewRaw", "messageContextMenu", false);
                        h.config_mut().set_value("viewRaw", "messageContextMenu", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "voiceButtons" {
                let mut col = div().flex().flex_col().gap_1();
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("showChatButton", true),
                    ("showMuteButton", true),
                    ("showDeafenButton", true),
                    ("muteSoundboard", true),
                    ("disableVideo", true),
                    ("useServer", false),
                    ("serverSelf", false),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("voiceButtons", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-vb-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("voiceButtons", k, def);
                            h.config_mut().set_value("voiceButtons", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let mut sel_row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let sbs = phoenix_darkcord::host().read().config().get_str("voiceButtons", "showButtonsSelf", "display");
                sel_row = sel_row.child(
                    compact_btn("dc-cfg-vb-self", format!("showButtonsSelf: {sbs}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("voiceButtons", "showButtonsSelf", "display");
                            let next = match cur.as_str() { "display" => "hide", "hide" => "disable", _ => "display" };
                            h.config_mut().set_value("voiceButtons", "showButtonsSelf", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let wns = phoenix_darkcord::host().read().config().get_str("voiceButtons", "whichNameToShow", "both");
                sel_row = sel_row.child(
                    compact_btn("dc-cfg-vb-name", format!("whichNameToShow: {wns}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("voiceButtons", "whichNameToShow", "both");
                            let next = match cur.as_str() { "both" => "global", "global" => "username", _ => "both" };
                            h.config_mut().set_value("voiceButtons", "whichNameToShow", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let pos = phoenix_darkcord::host().read().config().get_str("voiceButtons", "buttonPosition", "left");
                sel_row = sel_row.child(
                    compact_btn("dc-cfg-vb-pos", format!("buttonPosition: {pos}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("voiceButtons", "buttonPosition", "left");
                            let next = if cur == "right" { "left" } else { "right" };
                            h.config_mut().set_value("voiceButtons", "buttonPosition", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                col = col.child(row);
                col = col.child(sel_row);
                panel = panel.child(col);
            } else if sel_id == "voiceChatUtils" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let wa = phoenix_darkcord::host().read().config().get_usize("voiceChatUtils", "waitAfter", 5);
                row = row.child(
                    compact_btn("dc-cfg-vcu-after", format!("waitAfter: {wa}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("voiceChatUtils", "waitAfter", 5);
                            let next = if cur >= 20 { 1 } else { cur + 1 };
                            h.config_mut().set_value("voiceChatUtils", "waitAfter", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let ws = phoenix_darkcord::host().read().config().get_usize("voiceChatUtils", "waitSeconds", 2);
                row = row.child(
                    compact_btn("dc-cfg-vcu-sec", format!("waitSeconds: {ws}s"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("voiceChatUtils", "waitSeconds", 2);
                            let next = if cur >= 10 { 1 } else { cur + 1 };
                            h.config_mut().set_value("voiceChatUtils", "waitSeconds", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "voiceMessageTranscriber.desktop" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let model = phoenix_darkcord::host().read().config().get_str("voiceMessageTranscriber.desktop", "selectedModel", "onnx-community/whisper-base");
                let model_lbl = match model.as_str() {
                    "onnx-community/whisper-tiny" => "Tiny",
                    "onnx-community/whisper-small" => "Small",
                    "onnx-community/whisper-large-v3-turbo" => "Large v3 Turbo",
                    _ => "Base",
                };
                row = row.child(
                    compact_btn("dc-cfg-vmt-model", format!("selectedModel: {model_lbl}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("voiceMessageTranscriber.desktop", "selectedModel", "onnx-community/whisper-base");
                            let next = match cur.as_str() {
                                "onnx-community/whisper-tiny" => "onnx-community/whisper-base",
                                "onnx-community/whisper-base" => "onnx-community/whisper-small",
                                "onnx-community/whisper-small" => "onnx-community/whisper-large-v3-turbo",
                                _ => "onnx-community/whisper-tiny",
                            };
                            h.config_mut().set_value("voiceMessageTranscriber.desktop", "selectedModel", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                for (k, def) in [("embed", false), ("maintainHorizontal", false), ("useGpu", true), ("quantized", true)] {
                    let on = phoenix_darkcord::host().read().config().get_bool("voiceMessageTranscriber.desktop", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-vmt-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("voiceMessageTranscriber.desktop", k, def);
                            h.config_mut().set_value("voiceMessageTranscriber.desktop", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                row = row.child(
                    compact_btn("dc-cfg-vmt-clear", "Clear Cache Flag", BtnKind::CriticalSecondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            h.config_mut().set_value("voiceMessageTranscriber.desktop", "cacheCleared", serde_json::json!(true));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "voiceRejoin" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let dly = phoenix_darkcord::host().read().config().get_usize("voiceRejoin", "rejoinDelay", 2);
                row = row.child(
                    compact_btn("dc-cfg-vrj-delay", format!("rejoinDelay: {dly}s"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("voiceRejoin", "rejoinDelay", 2);
                            let next = if cur >= 10 { 1 } else { cur + 1 };
                            h.config_mut().set_value("voiceRejoin", "rejoinDelay", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let to = phoenix_darkcord::host().read().config().get_usize("voiceRejoin", "rejoinTimeout", 30);
                row = row.child(
                    compact_btn("dc-cfg-vrj-timeout", format!("rejoinTimeout: {to}s"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("voiceRejoin", "rejoinTimeout", 30);
                            let next = if cur >= 120 { 5 } else { cur + 5 };
                            h.config_mut().set_value("voiceRejoin", "rejoinTimeout", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let prev = phoenix_darkcord::host().read().config().get_str("voiceRejoin", "preventReconnectIfCallEnded", "both");
                row = row.child(
                    compact_btn("dc-cfg-vrj-prev", format!("preventReconnect: {prev}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("voiceRejoin", "preventReconnectIfCallEnded", "both");
                            let next = match cur.as_str() { "none" => "dms", "dms" => "servers", "servers" => "both", _ => "none" };
                            h.config_mut().set_value("voiceRejoin", "preventReconnectIfCallEnded", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let dms = phoenix_darkcord::host().read().config().get_bool("voiceRejoin", "applyOnlyToDms", false);
                row = row.child(
                    compact_btn(
                        "dc-cfg-vrj-dms",
                        format!("applyOnlyToDms: {}", if dms { "ON" } else { "OFF" }),
                        if dms { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("voiceRejoin", "applyOnlyToDms", false);
                        h.config_mut().set_value("voiceRejoin", "applyOnlyToDms", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "waitForSlot" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [("autoJoin", false), ("notificationSound", true)] {
                    let on = phoenix_darkcord::host().read().config().get_bool("waitForSlot", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-wfs-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("waitForSlot", k, def);
                            h.config_mut().set_value("waitForSlot", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                panel = panel.child(row);
            } else if sel_id == "webContextMenus.web" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let on = phoenix_darkcord::host().read().config().get_bool("webContextMenus.web", "addBack", false);
                row = row.child(
                    compact_btn(
                        "dc-cfg-wcm-add",
                        format!("addBack: {}", if on { "ON" } else { "OFF" }),
                        if on { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("webContextMenus.web", "addBack", false);
                        h.config_mut().set_value("webContextMenus.web", "addBack", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "webpackTarball" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let on = phoenix_darkcord::host().read().config().get_bool("webpackTarball", "patched", true);
                row = row.child(
                    compact_btn(
                        "dc-cfg-wpt-patched",
                        format!("patched: {}", if on { "ON" } else { "OFF" }),
                        if on { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("webpackTarball", "patched", true);
                        h.config_mut().set_value("webpackTarball", "patched", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "whitelistedEmojis" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [("defaultEmojis", true), ("serverEmojis", true), ("disableToasts", false)] {
                    let on = phoenix_darkcord::host().read().config().get_bool("whitelistedEmojis", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-wle-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("whitelistedEmojis", k, def);
                            h.config_mut().set_value("whitelistedEmojis", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                row = row.child(
                    compact_btn("dc-cfg-wle-reset", "Reset Emojis", BtnKind::CriticalSecondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            h.config_mut().set_value("whitelistedEmojis", "allowedList", serde_json::json!("[]"));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "whoReacted" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let on = phoenix_darkcord::host().read().config().get_bool("whoReacted", "avatarClick", false);
                row = row.child(
                    compact_btn(
                        "dc-cfg-wr-click",
                        format!("avatarClick: {}", if on { "ON" } else { "OFF" }),
                        if on { BtnKind::Active } else { BtnKind::Secondary },
                    )
                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        let next = !h.config().get_bool("whoReacted", "avatarClick", false);
                        h.config_mut().set_value("whoReacted", "avatarClick", serde_json::json!(next));
                        let _ = h.save_config();
                        cx.notify();
                    })),
                );
                panel = panel.child(row);
            } else if sel_id == "wigglyText" {
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let inten = phoenix_darkcord::host().read().config().get_usize("wigglyText", "intensity", 4);
                row = row.child(
                    compact_btn("dc-cfg-wt-int", format!("intensity: {inten}px"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("wigglyText", "intensity", 4);
                            let next = if cur >= 10 { 1 } else { cur + 1 };
                            h.config_mut().set_value("wigglyText", "intensity", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                panel = panel.child(row);
            } else if sel_id == "xsOverlay" {
                let mut col = div().flex().flex_col().gap_1();
                let mut row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                for (k, def) in [
                    ("preferUDP", false),
                    ("botNotifications", false),
                    ("serverNotifications", true),
                    ("dmNotifications", true),
                    ("groupDmNotifications", true),
                    ("callNotifications", true),
                    ("lengthBasedTimeout", true),
                ] {
                    let on = phoenix_darkcord::host().read().config().get_bool("xsOverlay", k, def);
                    row = row.child(
                        compact_btn(
                            SharedString::from(format!("dc-cfg-xso-{k}")),
                            format!("{k}: {}", if on { "ON" } else { "OFF" }),
                            if on { BtnKind::Active } else { BtnKind::Secondary },
                        )
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let next = !h.config().get_bool("xsOverlay", k, def);
                            h.config_mut().set_value("xsOverlay", k, serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                    );
                }
                let mut num_row = div().flex().flex_row().flex_wrap().gap_2().items_center();
                let sp = phoenix_darkcord::host().read().config().get_str("xsOverlay", "soundPath", "default");
                num_row = num_row.child(
                    compact_btn("dc-cfg-xso-sound", format!("soundPath: {sp}"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("xsOverlay", "soundPath", "default");
                            let next = match cur.as_str() { "default" => "warning", "warning" => "error", _ => "default" };
                            h.config_mut().set_value("xsOverlay", "soundPath", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let to = phoenix_darkcord::host().read().config().get_usize("xsOverlay", "timeout", 3);
                num_row = num_row.child(
                    compact_btn("dc-cfg-xso-timeout", format!("timeout: {to}s"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("xsOverlay", "timeout", 3);
                            let next = if cur >= 10 { 1 } else { cur + 1 };
                            h.config_mut().set_value("xsOverlay", "timeout", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let op = phoenix_darkcord::host().read().config().get_usize("xsOverlay", "opacity", 100);
                num_row = num_row.child(
                    compact_btn("dc-cfg-xso-op", format!("opacity: {op}%"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("xsOverlay", "opacity", 100);
                            let next = if cur >= 100 { 10 } else { cur + 10 };
                            h.config_mut().set_value("xsOverlay", "opacity", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let vol = phoenix_darkcord::host().read().config().get_usize("xsOverlay", "volume", 20);
                num_row = num_row.child(
                    compact_btn("dc-cfg-xso-vol", format!("volume: {vol}%"), BtnKind::Secondary)
                        .on_click(cx.listener(move |_this, _ev, _w, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_usize("xsOverlay", "volume", 20);
                            let next = if cur >= 100 { 0 } else { cur + 10 };
                            h.config_mut().set_value("xsOverlay", "volume", serde_json::json!(next));
                            let _ = h.save_config();
                            cx.notify();
                        })),
                );
                let port = phoenix_darkcord::host().read().config().get_usize("xsOverlay", "webSocketPort", 42070);
                let pc = phoenix_darkcord::host().read().config().get_str("xsOverlay", "pingColor", "#7289da");
                let cpc = phoenix_darkcord::host().read().config().get_str("xsOverlay", "channelPingColor", "#8a2be2");
                col = col.child(row);
                col = col.child(num_row);
                col = col.child(
                    div()
                        .text_xs()
                        .text_color(text_muted)
                        .child(format!("wsPort: {port} | pingColor: {pc} | channelPingColor: {cpc}")),
                );
                panel = panel.child(col);
            } else {
                let mut rows_div = div().flex().flex_col().gap_1().w_full();
                for (k, v) in stored_entries {
                    let row_key = k.clone();
                    if let Some(b) = v.as_bool() {
                        rows_div = rows_div.child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(div().text_xs().text_color(text_primary).child(k))
                                .child(
                                    compact_btn(
                                        SharedString::from(format!("dc-cfg-kv-{sel_id}-{row_key}")),
                                        if b { "ON" } else { "OFF" },
                                        if b { BtnKind::Primary } else { BtnKind::Secondary },
                                    )
                                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                        let mut h = phoenix_darkcord::host().write();
                                        let next = !h.config().get_bool(sel_id, &row_key, false);
                                        h.config_mut().set_value(sel_id, &row_key, serde_json::json!(next));
                                        let _ = h.save_config();
                                        cx.notify();
                                    })),
                                ),
                        );
                    } else {
                        rows_div = rows_div.child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(div().text_xs().text_color(text_primary).child(k))
                                .child(div().text_xs().text_color(text_muted).truncate().child(v.to_string())),
                        );
                    }
                }
                panel = panel.child(rows_div);
            }

            settings_modal = Some(
                div()
                    .id("dc-cfg-modal-card")
                    .flex()
                    .flex_col()
                    .gap_3()
                    .w_full()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .bg(rgb(0x1b1529))
                            .border_1()
                            .border_color(accent_purple)
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        compact_btn("dc-cfg-page-back", "← Back to Plugins", BtnKind::Secondary)
                                            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                                *SELECTED_SETTINGS_PLUGIN.lock() = None;
                                                cx.notify();
                                            })),
                                    )
                                    .child(div().text_sm().font_weight(gpui::FontWeight::SEMIBOLD).text_color(text_primary).child(sel_name))
                                    .child(
                                        div()
                                            .px_2()
                                            .py_1()
                                            .rounded_md()
                                            .bg(badge_bg)
                                            .text_xs()
                                            .text_color(accent_purple)
                                            .child(sel_cat),
                                    ),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(if is_live_runtime_hook(sel_id) { live_green } else { text_muted })
                                    .child(if is_live_runtime_hook(sel_id) { "Live Rust Hook Active" } else { "Runtime Module" }),
                            ),
                    )
                    .child(panel.shadow_lg())
                    .into_any_element(),
            );
        }
    }

    if let Some(modal) = settings_modal {
        root = root.child(modal);
        return root.into_any_element();
    }

    // Two-column DARKCORD card grid
    let mut grid = div().flex().flex_col().gap_2().w_full();
    for chunk in filtered.chunks(2) {
        let mut row_div = div().flex().flex_row().gap_2().w_full();
        for row in chunk {
            let id = row.id;
            let enabled = row.enabled;
            let cat_label = classify(id).label();
            let live_hook = is_live_runtime_hook(id);
            let toggle_label: SharedString = if enabled { "ON" } else { "OFF" }.into();
            let kind = if enabled { BtnKind::Primary } else { BtnKind::Secondary };
            let desc: SharedString = if row.description.is_empty() {
                "DARKCORD native Rust plugin".to_string()
            } else {
                row.description.to_string()
            }
            .into();

            let footer_text = if live_hook {
                if enabled { "Live hook active" } else { "Live hook ready" }
            } else if enabled {
                "Enabled in runtime"
            } else {
                "Runtime module ready"
            };
            let footer_color = if enabled && live_hook { live_green } else { text_muted };

            let toggle_btn = compact_btn(
                SharedString::from(format!("darkcord-toggle-{id}")),
                toggle_label,
                kind,
            )
            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                let mut host = phoenix_darkcord::host().write();
                let next = !host.config().is_enabled(id);
                host.set_enabled(id, next);
                if let Err(err) = host.save_config() {
                    eprintln!("[phoenix-darkcord] failed to persist config for {id}: {err}");
                }
                cx.notify();
            }));

            let test_btn = compact_btn(
                SharedString::from(format!("darkcord-test-{id}")),
                "Test",
                BtnKind::Secondary,
            )
            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                let host = phoenix_darkcord::host().read();
                let active = host.config().is_enabled(id);
                let sample = host.on_before_send(0, "https://example.com/?utm_source=darkcord".to_string());
                phoenix_darkcord::log::plugin(
                    id,
                    format!(
                        "Plugin test: enabled={active} live_hook={} send_hook_out={}",
                        is_live_runtime_hook(id),
                        sample.join(" | ")
                    ),
                );
                cx.notify();
            }));

            let star_btn = compact_btn(
                SharedString::from(format!("darkcord-star-{id}")),
                if phoenix_darkcord::is_starred(id) { "★" } else { "☆" },
                if phoenix_darkcord::is_starred(id) { BtnKind::Primary } else { BtnKind::Secondary },
            )
            .on_click(cx.listener(move |_this, _ev, _w, cx| {
                phoenix_darkcord::toggle_star(id);
                cx.notify();
            }));

            let card = div()
                .flex()
                .flex_col()
                .justify_between()
                .gap_1()
                .p_2()
                .flex_1()
                .min_w_0()
                .rounded_md()
                .bg(if enabled { card_enabled_bg } else { card_bg })
                .border_1()
                .border_color(if enabled { accent_purple } else { card_border })
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .text_sm()
                                .text_color(text_primary)
                                .min_w_0()
                                .truncate()
                                .child(row.name),
                        )
                        .child(
                            div()
                                .px_1()
                                .rounded_md()
                                .bg(badge_bg)
                                .text_xs()
                                .text_color(accent_purple)
                                .flex_none()
                                .child(cat_label),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(text_muted)
                        .line_clamp(2)
                        .child(desc),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(footer_color)
                                        .truncate()
                                        .child(footer_text),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(0x6d6680))
                                        .truncate()
                                        .child("by Darko (1562110903434879088)"),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .flex_none()
                                .gap_1()
                                .child(
                                    compact_btn(
                                        SharedString::from(format!("darkcord-cfg-{id}")),
                                        "⚙",
                                        if *SELECTED_SETTINGS_PLUGIN.lock() == Some(id) {
                                            BtnKind::Primary
                                        } else {
                                            BtnKind::Secondary
                                        },
                                    )
                                    .on_click(cx.listener(move |_this, _ev, _w, cx| {
                                        let mut sel = SELECTED_SETTINGS_PLUGIN.lock();
                                        if *sel == Some(id) {
                                            *sel = None;
                                        } else {
                                            *sel = Some(id);
                                        }
                                        cx.notify();
                                    })),
                                )
                                .child(test_btn)
                                .child(star_btn)
                                .child(toggle_btn),
                        ),
                );

            row_div = row_div.child(card);
        }
        if chunk.len() == 1 {
            row_div = row_div.child(div().flex_1().min_w_0());
        }
        grid = grid.child(row_div);
    }

    root = root.child(grid);
    root.into_any_element()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LogTab {
    All,
    Edits,
    Security,
    SendTrail,
}

impl LogTab {
    const ALL: &[LogTab] = &[Self::All, Self::Edits, Self::Security, Self::SendTrail];
    fn label(self) -> &'static str {
        match self {
            Self::All => "All Logs",
            Self::Edits => "Edits & Deletes",
            Self::Security => "Security Alerts",
            Self::SendTrail => "Send Trail",
        }
    }
}

static ACTIVE_LOG_TAB: LazyLock<Mutex<LogTab>> = LazyLock::new(|| Mutex::new(LogTab::All));

pub fn logs_page<H: SettingsViewHost>(_app: &H, cx: &mut Context<H>) -> AnyElement {
    let accent_purple = rgb(0xa855f7);
    let entries = phoenix_darkcord::log::snapshot();
    let cfg_path = DarkcordConfig::default_path().display().to_string();
    let status_note = LAST_LOGS_STATUS.lock().clone();
    let loaded_count = phoenix_darkcord::host().read().plugins().len();
    let tab = *ACTIVE_LOG_TAB.lock();

    let mut root = div().flex().flex_col().gap_3().w_full();

    root = root.child(
        div()
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .rounded_md()
            .bg(rgb(0x191026))
            .border_1()
            .border_color(accent_purple)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_base()
                            .text_color(rgb(0xf5f2ff))
                            .child("DARKCORD Logs & Console"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(0x9e97b0))
                            .child(format!(
                                "{} events logged • {} loaded plugins • Config: {cfg_path}",
                                entries.len(),
                                loaded_count
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        controls::button(
                            "dc-logs-test-all-copy",
                            SharedString::from(format!("Test All {loaded_count} & Copy Report")),
                            BtnKind::Primary,
                        )
                        .on_click(cx.listener(|_this, _ev, _w, cx| {
                            let report = phoenix_darkcord::run_full_plugin_diagnostics();
                            let first_line = report.lines().next().unwrap_or("Diagnostic complete").to_string();
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(report));
                            *LAST_LOGS_STATUS.lock() = Some(format!("Copied full report to clipboard — {first_line}"));
                            cx.notify();
                        })),
                    )
                    .child(
                        controls::button("dc-logs-copy-all", "Copy All Logs", BtnKind::Secondary)
                            .on_click(cx.listener(|_this, _ev, _w, cx| {
                                let text = phoenix_darkcord::log::format_all();
                                let count = phoenix_darkcord::log::count();
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                                *LAST_LOGS_STATUS.lock() = Some(format!("Copied {count} log entries to clipboard."));
                                cx.notify();
                            })),
                    )
                    .child(
                        controls::button("dc-logs-selftest", "Run Plugin Test", BtnKind::Secondary)
                            .on_click(cx.listener(|_this, _ev, _w, cx| {
                                phoenix_darkcord::run_self_test();
                                *LAST_LOGS_STATUS.lock() = Some("Ran core plugin self-test.".to_string());
                                cx.notify();
                            })),
                    )
                    .child(
                        controls::button("dc-logs-clear", "Clear", BtnKind::Secondary)
                            .on_click(cx.listener(|_this, _ev, _w, cx| {
                                phoenix_darkcord::log::clear();
                                *LAST_LOGS_STATUS.lock() = None;
                                cx.notify();
                            })),
                    ),
            ),
    );

    // Log view filter tabs
    let mut tabs_row = div().flex().flex_row().flex_wrap().gap_1().w_full();
    for &t in LogTab::ALL {
        let kind = if t == tab { BtnKind::Primary } else { BtnKind::Secondary };
        tabs_row = tabs_row.child(
            controls::button(SharedString::from(format!("dc-log-tab-{t:?}")), t.label(), kind)
                .on_click(cx.listener(move |_this, _ev, _w, cx| {
                    *ACTIVE_LOG_TAB.lock() = t;
                    cx.notify();
                })),
        );
    }
    root = root.child(tabs_row);

    if let Some(note) = status_note {
        root = root.child(
            div()
                .p_2()
                .rounded_md()
                .bg(rgb(0x1d142b))
                .border_1()
                .border_color(accent_purple)
                .text_xs()
                .text_color(rgb(0xf5f2ff))
                .child(note),
        );
    }

    match tab {
        LogTab::Edits => {
            let edits = phoenix_darkcord::recent_edits(50);
            if edits.is_empty() {
                root = root.child(
                    div()
                        .p_3()
                        .rounded_md()
                        .bg(rgb(0x15131c))
                        .text_xs()
                        .text_color(rgb(0x9e97b0))
                        .child("No message edits captured yet. Enable messageLoggerEnhanced and edit a message."),
                );
            } else {
                for (i, e) in edits.iter().enumerate() {
                    root = root.child(
                        div()
                            .id(SharedString::from(format!("dc-edit-row-{i}")))
                            .flex()
                            .flex_col()
                            .gap_1()
                            .p_2()
                            .rounded_md()
                            .bg(rgb(0x15131c))
                            .border_1()
                            .border_color(accent_purple)
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(accent_purple)
                                    .child(format!("Edit in ch={} msg={}", e.channel_id, e.message_id)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(0xf87171))
                                    .child(format!("Before: {}", e.previous_content)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(0x34d399))
                                    .child(format!("After: {}", e.new_content)),
                            ),
                    );
                }
            }
        }
        LogTab::SendTrail => {
            let trail = phoenix_darkcord::send_trail();
            if trail.is_empty() {
                root = root.child(
                    div()
                        .p_3()
                        .rounded_md()
                        .bg(rgb(0x15131c))
                        .text_xs()
                        .text_color(rgb(0x9e97b0))
                        .child("No sent messages tracked yet. Enable sendTrail and send a message."),
                );
            } else {
                for (i, (ch, mid, preview)) in trail.iter().enumerate() {
                    root = root.child(
                        div()
                            .id(SharedString::from(format!("dc-trail-row-{i}")))
                            .flex()
                            .flex_col()
                            .gap_1()
                            .p_2()
                            .rounded_md()
                            .bg(rgb(0x15131c))
                            .border_1()
                            .border_color(rgb(0x2a2636))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(accent_purple)
                                    .child(format!("ch={ch} msg={mid}")),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(0x9e97b0))
                                    .child(preview.clone()),
                            ),
                    );
                }
            }
        }
        LogTab::All | LogTab::Security => {
            let filtered: Vec<_> = entries
                .iter()
                .filter(|e| {
                    if tab == LogTab::Security {
                        e.level == phoenix_darkcord::log::LogLevel::Alert
                            || e.source.contains("darkosLinkChecker")
                            || e.source.contains("webCordHardened")
                    } else {
                        true
                    }
                })
                .collect();

            if filtered.is_empty() {
                root = root.child(
                    div()
                        .p_3()
                        .rounded_md()
                        .bg(c(tok(idx::BACKGROUND_SECONDARY_ALT)))
                        .text_xs()
                        .text_color(c(tok(idx::TEXT_MUTED)))
                        .child("No matching events yet. Click 'Test All & Copy Report' or use DARKCORD to capture live events."),
                );
            } else {
                for (i, entry) in filtered.iter().enumerate() {
                    let level_color = match entry.level {
                        phoenix_darkcord::log::LogLevel::Alert => rgb(0xf87171),
                        phoenix_darkcord::log::LogLevel::Warn => rgb(0xfbbf24),
                        phoenix_darkcord::log::LogLevel::Plugin => accent_purple,
                        phoenix_darkcord::log::LogLevel::Info => c(tok(idx::TEXT_MUTED)).into(),
                    };
                    root = root.child(
                        div()
                            .id(SharedString::from(format!("dc-log-row-{i}")))
                            .flex()
                            .flex_col()
                            .gap_1()
                            .p_2()
                            .rounded_md()
                            .bg(rgb(0x15131c))
                            .border_1()
                            .border_color(rgb(0x2a2636))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap_2()
                                    .child(div().text_xs().text_color(level_color).child(entry.level.label()))
                                    .child(div().text_xs().text_color(rgb(0xf5f2ff)).child(entry.source.clone())),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(0x9e97b0))
                                    .child(entry.message.clone()),
                            ),
                    );
                }
            }
        }
    }

    root.into_any_element()
}

// ===========================================================================
// Companion DARKCORD Settings Sidebar Tabs (matching Electron DARKCORD 1-to-1)
// ===========================================================================

static WATCHER_SCOPE: LazyLock<Mutex<&'static str>> = LazyLock::new(|| Mutex::new("person"));
static WATCHER_FILTER: LazyLock<Mutex<&'static str>> = LazyLock::new(|| Mutex::new("all"));
static WATCHER_COLLAPSED: LazyLock<Mutex<bool>> = LazyLock::new(|| Mutex::new(false));
static WATCHER_STATUS: LazyLock<Mutex<Option<String>>> = LazyLock::new(|| Mutex::new(None));
static DC_SETTINGS_STATUS: LazyLock<Mutex<Option<String>>> = LazyLock::new(|| Mutex::new(None));

fn dc_hero<H: SettingsViewHost>(title: &'static str, subtitle: impl Into<SharedString>, _cx: &mut Context<H>, right: Vec<AnyElement>) -> gpui::Div {
    let mut actions = div().flex().flex_row().flex_wrap().gap_2().items_center();
    for el in right {
        actions = actions.child(el);
    }
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .p_3()
        .rounded_lg()
        .bg(rgb(0x161221))
        .border_1()
        .border_color(rgb(0x3a265c))
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(div().text_lg().font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(0xf5f2ff)).child(title))
                .child(div().text_xs().text_color(rgb(0xb4a9cf)).child(subtitle.into())),
        )
        .child(actions)
}

fn dc_stat_card(label: &'static str, value: impl Into<SharedString>, accent: u32) -> gpui::Div {
    div()
        .flex_1()
        .min_w(gpui::px(110.))
        .flex()
        .flex_col()
        .gap_1()
        .p_3()
        .rounded_md()
        .bg(rgb(0x14111c))
        .border_1()
        .border_color(rgb(0x2b233d))
        .border_t_2()
        .border_color(rgb(accent))
        .child(div().text_lg().font_weight(gpui::FontWeight::BOLD).text_color(rgb(0xf5f2ff)).child(value.into()))
        .child(div().text_xs().text_color(rgb(0x9e97b0)).child(label))
}

fn dc_toggle_row<H: SettingsViewHost>(
    id: &'static str,
    title: &'static str,
    desc: &'static str,
    plugin_id: &'static str,
    key: &'static str,
    default_on: bool,
    cx: &mut Context<H>,
) -> AnyElement {
    let on = phoenix_darkcord::host().read().config().get_bool(plugin_id, key, default_on);
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .p_3()
        .rounded_lg()
        .bg(if on { rgb(0x1c162b) } else { rgb(0x15121f) })
        .border_1()
        .border_color(if on { rgb(0x5b3fa6) } else { rgb(0x2a2438) })
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(div().text_sm().font_weight(gpui::FontWeight::MEDIUM).text_color(rgb(0xf5f2ff)).child(title))
                .child(div().text_xs().text_color(rgb(0x9e97b0)).child(desc)),
        )
        .child(
            div()
                .id(id)
                .cursor_pointer()
                .hover(|s| s.opacity(0.9))
                .child(dc_pill_switch(on))
                .cursor_pointer()
                .on_click(cx.listener(move |_a, _, _, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    let cur = h.config().get_bool(plugin_id, key, default_on);
                    h.config_mut().set_value(plugin_id, key, serde_json::json!(!cur));
                    let _ = h.save_config();
                    cx.notify();
                }))
                ,
        )
        .into_any_element()
}

/// Full `Watcher` (`Surveillance`) Settings Tab — matches `src/darkcordplugins/Surveillance/components/SurveillanceTab.tsx`.
pub fn watcher_page<H: SettingsViewHost>(_app: &H, cx: &mut Context<H>) -> AnyElement {
    let scope = *WATCHER_SCOPE.lock();
    let filter = *WATCHER_FILTER.lock();
    let collapsed = *WATCHER_COLLAPSED.lock();
    let status = WATCHER_STATUS.lock().clone();

    let (enabled, watched_users, watched_servers, log_voice, log_status, track_self) = {
        let h = phoenix_darkcord::host().read();
        let cfg = h.config();
        (
            cfg.is_enabled("Surveillance"),
            cfg.get_string_list("Surveillance", "users"),
            cfg.get_string_list("Surveillance", "servers"),
            cfg.get_bool("Surveillance", "logVoice", true),
            cfg.get_bool("Surveillance", "logStatus", true),
            cfg.get_bool("Surveillance", "trackSelf", false),
        )
    };

    let all_events = phoenix_darkcord::plugins::hooks::SurveillancePlugin::recent();
    let scoped_events: Vec<_> = all_events
        .iter()
        .rev()
        .filter(|ev| {
            let is_server = ev.kind.starts_with("channel_")
                || ev.kind.starts_with("thread_")
                || ev.kind.starts_with("guild_")
                || ev.kind.starts_with("role_");
            if scope == "server" { is_server } else { !is_server }
        })
        .cloned()
        .collect();

    let unique_users: std::collections::BTreeSet<u64> = scoped_events.iter().map(|e| e.user_id).collect();
    let unique_channels: std::collections::BTreeSet<u64> = scoped_events.iter().map(|e| e.channel_id).collect();

    let filtered_events: Vec<_> = scoped_events
        .iter()
        .filter(|ev| match filter {
            "messages" => ev.kind.starts_with("message") || ev.kind.starts_with("reaction") || ev.kind == "typing",
            "voice" => ev.kind.starts_with("voice"),
            "presence" => ev.kind == "status" || ev.kind.starts_with("activity"),
            "server" => ev.kind.starts_with("channel_") || ev.kind.starts_with("thread_") || ev.kind.starts_with("guild_") || ev.kind.starts_with("role_"),
            _ => true,
        })
        .cloned()
        .collect();

    let export_label = if scope == "server" { "Export Server JSON" } else { "Export User JSON" };
    let clear_label = if scope == "server" { "Clear Server Events" } else { "Clear User Events" };
    let target_label = if scope == "server" { "Servers" } else { "Users" };
    let target_count = if scope == "server" { watched_servers.len() } else { watched_users.len() };
    let status_text = if enabled { "LIVE" } else { "DISABLED" };

    let export_btn = div()
        .id("dc-watcher-export")
        .px_3()
        .py_1()
        .rounded_md()
        .bg(rgb(0x2a2438))
        .border_1()
        .border_color(rgb(0x4a3869))
        .text_xs()
        .text_color(rgb(0xf5f2ff))
        .cursor_pointer()
        .on_click(cx.listener(move |_a, _, _, cx| {
            let evs = phoenix_darkcord::plugins::hooks::SurveillancePlugin::recent();
            let json = serde_json::json!(
                evs.iter()
                    .map(|e| serde_json::json!({
                        "user_id": e.user_id.to_string(),
                        "channel_id": e.channel_id.to_string(),
                        "kind": e.kind,
                        "summary": e.summary,
                        "at_unix": e.at_unix,
                    }))
                    .collect::<Vec<_>>()
            );
            let txt = serde_json::to_string_pretty(&json).unwrap_or_default();
            let dir = phoenix_darkcord::darkcord_data_dir();
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(dir.join("watcher_export.json"), &txt);
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(txt));
            *WATCHER_STATUS.lock() = Some(format!("Exported {} event(s) to clipboard & watcher_export.json.", evs.len()));
            cx.notify();
        }))
        .child(export_label);

    let clear_btn = div()
        .id("dc-watcher-clear-ev")
        .px_3()
        .py_1()
        .rounded_md()
        .bg(rgb(0x3a1d28))
        .border_1()
        .border_color(rgb(0x8e2c44))
        .text_xs()
        .text_color(rgb(0xffb4c1))
        .cursor_pointer()
        .on_click(cx.listener(|_a, _, _, cx| {
            phoenix_darkcord::plugins::hooks::SurveillancePlugin::clear();
            *WATCHER_STATUS.lock() = Some("Surveillance events cleared.".to_string());
            cx.notify();
        }))
        .child(clear_label);

    let mut root = div().flex().flex_col().gap_3().w_full();

    // Header
    root = root.child(dc_hero(
        "Watcher",
        format!("Status: {status_text} · Logs voice, presence, message, and server events for watched targets."),
        cx,
        vec![export_btn.into_any_element(), clear_btn.into_any_element()],
    ));

    if let Some(msg) = status {
        root = root.child(
            div()
                .px_3()
                .py_2()
                .rounded_md()
                .bg(rgb(0x1f1930))
                .border_1()
                .border_color(rgb(0x7c3aed))
                .text_xs()
                .text_color(rgb(0xd8b4fe))
                .child(msg),
        );
    }

    // Scope Tabs: People / Servers
    let scope_tab = |id: &'static str, key: &'static str, title: &'static str, count: usize, cx: &mut Context<H>| {
        let active = scope == key;
        div()
            .id(id)
            .flex_1()
            .flex()
            .flex_col()
            .gap_1()
            .p_3()
            .rounded_md()
            .cursor_pointer()
            .bg(if active { rgb(0x281c42) } else { rgb(0x14111c) })
            .border_1()
            .border_color(if active { rgb(0xa855f7) } else { rgb(0x2b233d) })
            .on_click(cx.listener(move |_a, _, _, cx| {
                *WATCHER_SCOPE.lock() = key;
                cx.notify();
            }))
            .child(div().text_sm().font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(0xf5f2ff)).child(title))
            .child(div().text_xs().text_color(rgb(0x9e97b0)).child(format!("{count} targets")))
    };
    root = root.child(
        div()
            .flex()
            .flex_row()
            .gap_2()
            .child(scope_tab("dc-watcher-tab-people", "person", "People", watched_users.len(), cx))
            .child(scope_tab("dc-watcher-tab-servers", "server", "Servers", watched_servers.len(), cx)),
    );

    // 4 Stat Cards
    root = root.child(
        div()
            .flex()
            .flex_row()
            .gap_2()
            .child(dc_stat_card("Events", scoped_events.len().to_string(), 0xa855f7))
            .child(dc_stat_card("Users", unique_users.len().to_string(), 0x22c55e))
            .child(dc_stat_card("Servers", watched_servers.len().to_string(), 0x3b82f6))
            .child(dc_stat_card("Channels", unique_channels.len().to_string(), 0xf59e0b)),
    );

    // Target Management Panel
    let mut target_panel = div()
        .flex()
        .flex_col()
        .gap_2()
        .p_3()
        .rounded_lg()
        .bg(rgb(0x14111c))
        .border_1()
        .border_color(rgb(0x2b233d))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_sm()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(rgb(0xf5f2ff))
                        .child(if scope == "server" { "Watched Servers" } else { "Watched People" }),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .child(
                            div()
                                .id("dc-watcher-collapse")
                                .px_2()
                                .py_1()
                                .rounded_md()
                                .bg(rgb(0x241e33))
                                .text_xs()
                                .text_color(rgb(0xd8cce8))
                                .cursor_pointer()
                                .on_click(cx.listener(|_a, _, _, cx| {
                                    let mut c = WATCHER_COLLAPSED.lock();
                                    *c = !*c;
                                    cx.notify();
                                }))
                                .child(if collapsed { "Open" } else { "Close" }),
                        )
                        .child(
                            div()
                                .id("dc-watcher-clear-targets")
                                .px_2()
                                .py_1()
                                .rounded_md()
                                .bg(rgb(0x3a1d28))
                                .text_xs()
                                .text_color(rgb(0xffb4c1))
                                .cursor_pointer()
                                .on_click(cx.listener(move |_a, _, _, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let k = if scope == "server" { "servers" } else { "users" };
                                    h.config_mut().set_value("Surveillance", k, serde_json::json!([]));
                                    let _ = h.save_config();
                                    *WATCHER_STATUS.lock() = Some(format!("Cleared watched {k}."));
                                    cx.notify();
                                }))
                                .child(format!("Clear {target_label}")),
                        ),
                ),
        );

    if collapsed {
        target_panel = target_panel.child(div().text_xs().text_color(rgb(0x9e97b0)).child(format!("{target_count} targets selected")));
    } else {
        let targets = if scope == "server" { watched_servers.clone() } else { watched_users.clone() };
        let mut pills = div().flex().flex_row().flex_wrap().gap_2();
        if targets.is_empty() {
            pills = pills.child(
                div()
                    .text_xs()
                    .text_color(rgb(0x9e97b0))
                    .child("No targets selected yet. Right-click any user or server and choose Watch, or paste IDs into darkcord-plugins.json under Surveillance.users / servers."),
            );
        } else {
            for (idx_i, tid) in targets.iter().enumerate() {
                let tid_rm = tid.clone();
                pills = pills.child(
                    div()
                        .id(("dc-watcher-pill", idx_i))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .bg(rgb(0x231b36))
                        .border_1()
                        .border_color(rgb(0x4c3575))
                        .text_xs()
                        .text_color(rgb(0xf5f2ff))
                        .child(tid.clone())
                        .child(
                            div()
                                .id(("dc-watcher-pill-rm", idx_i))
                                .text_color(rgb(0xff8fa3))
                                .cursor_pointer()
                                .on_click(cx.listener(move |_a, _, _, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let k = if scope == "server" { "servers" } else { "users" };
                                    let mut list = h.config().get_string_list("Surveillance", k);
                                    list.retain(|x| x != &tid_rm);
                                    h.config_mut().set_value("Surveillance", k, serde_json::json!(list));
                                    let _ = h.save_config();
                                    cx.notify();
                                }))
                                .child("×"),
                        ),
                );
            }
        }
        target_panel = target_panel.child(div().text_xs().font_weight(gpui::FontWeight::MEDIUM).text_color(rgb(0xd8b4fe)).child(format!("{target_count} targets selected"))).child(pills);
    }
    root = root.child(target_panel);

    // Watcher Plugin Settings Toggles
    root = root.child(
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(dc_toggle_row("dc-watch-voice", "Log Voice Events", "Capture voice joins, leaves, moves, mute/deafen, and streaming updates.", "Surveillance", "logVoice", log_voice, cx))
            .child(dc_toggle_row("dc-watch-status", "Log Presence & Status", "Capture online/idle/dnd/offline transitions and activities.", "Surveillance", "logStatus", log_status, cx))
            .child(dc_toggle_row("dc-watch-self", "Track Self", "Also log your own voice and presence events.", "Surveillance", "trackSelf", track_self, cx)),
    );

    // Event Filter Pills
    let mut filter_bar = div().flex().flex_row().flex_wrap().gap_2();
    for (fid, flabel) in [("all", "All"), ("messages", "Messages"), ("voice", "Voice"), ("presence", "Presence"), ("server", "Server")] {
        let active = filter == fid;
        filter_bar = filter_bar.child(
            div()
                .id(("dc-watcher-filter", fid.as_ptr() as usize))
                .px_3()
                .py_1()
                .rounded_full()
                .cursor_pointer()
                .text_xs()
                .font_weight(gpui::FontWeight::MEDIUM)
                .bg(if active { rgb(0x7c3aed) } else { rgb(0x1b1626) })
                .border_1()
                .border_color(if active { rgb(0xc084fc) } else { rgb(0x322847) })
                .text_color(if active { rgb(0xffffff) } else { rgb(0xb4a9cf) })
                .on_click(cx.listener(move |_a, _, _, cx| {
                    *WATCHER_FILTER.lock() = fid;
                    cx.notify();
                }))
                .child(flabel),
        );
    }
    root = root.child(filter_bar);

    // Event Feed
    if filtered_events.is_empty() {
        root = root.child(
            div()
                .p_4()
                .rounded_lg()
                .bg(rgb(0x14111c))
                .border_1()
                .border_color(rgb(0x2b233d))
                .text_xs()
                .text_color(rgb(0x9e97b0))
                .child("No matching watcher events recorded yet. Events appear live as watched targets send/delete messages, join voice, or change status."),
        );
    } else {
        for ev in filtered_events.iter().take(120) {
            let badge_color = match ev.kind {
                "message_delete" => rgb(0xef4444),
                "message_edit" | "message_update" => rgb(0xf59e0b),
                "voice_join" | "voice_leave" | "voice_move" | "voice_state_update" => rgb(0x22c55e),
                _ => rgb(0xa855f7),
            };
            root = root.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_3()
                    .rounded_md()
                    .bg(rgb(0x15121f))
                    .border_1()
                    .border_color(rgb(0x2a2438))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .child(div().px_2().py_0p5().rounded_sm().bg(badge_color).text_xs().font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(0xffffff)).child(ev.kind))
                                    .child(div().text_xs().font_weight(gpui::FontWeight::MEDIUM).text_color(rgb(0xf5f2ff)).child(format!("user={} · ch={}", ev.user_id, ev.channel_id))),
                            )
                            .child(div().text_xs().text_color(rgb(0x9e97b0)).child(format!("t={}", ev.at_unix))),
                    )
                    .child(div().text_xs().text_color(rgb(0xd8cce8)).child(ev.summary.clone())),
            );
        }
    }

    root.into_any_element()
}

pub fn settings_page<H: SettingsViewHost>(_app: &H, cx: &mut Context<H>) -> AnyElement {
    let status = DC_SETTINGS_STATUS.lock().clone();
    let cfg_path = DarkcordConfig::default_path().display().to_string();
    let (loaded, enabled) = {
        let h = phoenix_darkcord::host().read();
        let l = h.plugins().len();
        let e = h.plugins().iter().filter(|p| h.config().is_enabled(p.id())).count();
        (l, e)
    };
    let mut root = div().flex().flex_col().gap_3().w_full();
    root = root.child(dc_hero("DARKCORD Settings", format!("Native Rust engine · {enabled}/{loaded} plugins enabled · {cfg_path}"), cx, vec![
        div()
            .id("dc-settings-save")
            .px_3()
            .py_1()
            .rounded_md()
            .bg(rgb(0x7c3aed))
            .text_xs()
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(rgb(0xffffff))
            .cursor_pointer()
            .on_click(cx.listener(|_a, _, _, cx| {
                let _ = phoenix_darkcord::host().read().save_config();
                *DC_SETTINGS_STATUS.lock() = Some("Saved darkcord-plugins.json.".to_string());
                cx.notify();
            }))
            .child("Save Config")
            .into_any_element(),
    ]));
    if let Some(s) = status {
        root = root.child(div().text_xs().text_color(rgb(0xd8b4fe)).child(s));
    }
    root = root.child(
        div()
            .flex()
            .flex_row()
            .gap_2()
            .child(dc_stat_card("Enabled", enabled.to_string(), 0xa855f7))
            .child(dc_stat_card("Total Loaded", loaded.to_string(), 0x3b82f6))
            .child(dc_stat_card("Data Dir", phoenix_darkcord::darkcord_data_dir().file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "darkcord".into()), 0x22c55e)),
    );
    root = root.child(dc_toggle_row("dc-set-notelemetry", "Disable Telemetry", "Block Discord analytics and crash reporting requests.", "noTrack", "enabled", true, cx));
    root = root.child(dc_toggle_row("dc-set-stealth", "Stealth Mode", "Hide all DARKCORD plugin buttons without disabling them. Shortcut: Ctrl+Shift+H.", "stealthMode", "active", false, cx));
    root = root.child(dc_toggle_row("dc-set-ai", "Darkcord AI Sidebar", "Show Darkcord AI underneath Shop in the DM sidebar.", "darkcordAI", "enabled", true, cx));
    root = root.child(dc_toggle_row("dc-set-watcher", "Watcher Monitoring", "Enable live Surveillance event capture for watched targets.", "Surveillance", "enabled", true, cx));
    root.into_any_element()
}

static THEMES_STATUS: LazyLock<Mutex<Option<String>>> = LazyLock::new(|| Mutex::new(None));

pub fn themes_page<H: SettingsViewHost>(_app: &H, cx: &mut Context<H>) -> AnyElement {
    let dir = phoenix_darkcord::darkcord_data_dir().join("themes");
    let _ = std::fs::create_dir_all(&dir);
    let mut files: Vec<String> = std::fs::read_dir(&dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().to_string();
                    let lower = name.to_lowercase();
                    if lower.ends_with(".css") || lower.ends_with(".json") {
                        Some(name)
                    } else {
                        None
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    let enabled_themes = phoenix_darkcord::host().read().config().get_string_list("themes", "enabledThemes");
    let enabled_count = files.iter().filter(|f| enabled_themes.contains(f)).count();
    let status = THEMES_STATUS.lock().clone();
    let dir_copy = dir.display().to_string();

    let copy_dir_btn = div()
        .id("dc-themes-copy-dir")
        .px_3()
        .py_1()
        .rounded_md()
        .bg(rgb(0x2a2438))
        .border_1()
        .border_color(rgb(0x4a3869))
        .text_xs()
        .text_color(rgb(0xf5f2ff))
        .cursor_pointer()
        .on_click(cx.listener(move |_a, _, _, cx| {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(dir_copy.clone()));
            *THEMES_STATUS.lock() = Some("Copied themes folder path to clipboard.".to_string());
            cx.notify();
        }))
        .child("Copy Folder Path");

    let reload_btn = div()
        .id("dc-themes-reload")
        .px_3()
        .py_1()
        .rounded_md()
        .bg(rgb(0x7c3aed))
        .text_xs()
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(rgb(0xffffff))
        .cursor_pointer()
        .on_click(cx.listener(|_a, _, _, cx| {
            *THEMES_STATUS.lock() = Some("Reloaded themes directory.".to_string());
            cx.notify();
        }))
        .child("Reload Themes");

    let mut root = div()
        .flex()
        .flex_col()
        .gap_3()
        .w_full()
        .child(dc_hero("Themes", format!("Themes folder: {}", dir.display()), cx, vec![copy_dir_btn.into_any_element(), reload_btn.into_any_element()]))
        .child(
            div()
                .flex()
                .flex_row()
                .gap_2()
                .child(dc_stat_card("Installed", files.len().to_string(), 0xa855f7))
                .child(dc_stat_card("Enabled", enabled_count.to_string(), 0x22c55e))
                .child(dc_stat_card("Engine", "Native GPUI", 0x3b82f6)),
        );

    if let Some(msg) = status {
        root = root.child(
            div()
                .px_3()
                .py_2()
                .rounded_md()
                .bg(rgb(0x1f1930))
                .border_1()
                .border_color(rgb(0x7c3aed))
                .text_xs()
                .text_color(rgb(0xd8b4fe))
                .child(msg),
        );
    }

    if files.is_empty() {
        root = root.child(
            div()
                .p_4()
                .rounded_lg()
                .bg(rgb(0x14111c))
                .border_1()
                .border_color(rgb(0x2b233d))
                .text_xs()
                .text_color(rgb(0x9e97b0))
                .child("No themes found yet. Drop .css, .theme.css, or .json theme files into your themes folder and click Reload Themes."),
        );
    } else {
        for (ti, fname) in files.iter().enumerate() {
            let on = enabled_themes.contains(fname);
            let fn_toggle = fname.clone();
            let size_kb = std::fs::metadata(dir.join(fname)).map(|m| m.len() / 1024).unwrap_or(0);
            root = root.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .p_3()
                    .rounded_md()
                    .bg(rgb(0x15121f))
                    .border_1()
                    .border_color(if on { rgb(0x7c3aed) } else { rgb(0x2a2438) })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_sm().font_weight(gpui::FontWeight::MEDIUM).text_color(rgb(0xf5f2ff)).child(fname.clone()))
                            .child(div().text_xs().text_color(rgb(0x9e97b0)).child(format!("{size_kb} KB · {}", if on { "Active" } else { "Inactive" }))),
                    )
                    .child(
                        div()
                            .id(("dc-theme-toggle", ti))
                            .px_3()
                            .py_1()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(if on { rgb(0x7c3aed) } else { rgb(0x2a2438) })
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(if on { rgb(0xffffff) } else { rgb(0xb4a9cf) })
                            .on_click(cx.listener(move |_a, _, _, cx| {
                                let mut h = phoenix_darkcord::host().write();
                                let mut list = h.config().get_string_list("themes", "enabledThemes");
                                if let Some(pos) = list.iter().position(|x| x == &fn_toggle) {
                                    list.remove(pos);
                                    *THEMES_STATUS.lock() = Some(format!("Disabled theme: {fn_toggle}"));
                                } else {
                                    list.push(fn_toggle.clone());
                                    *THEMES_STATUS.lock() = Some(format!("Enabled theme: {fn_toggle}"));
                                }
                                h.config_mut().set_value("themes", "enabledThemes", serde_json::json!(list));
                                let _ = h.save_config();
                                cx.notify();
                            }))
                            .child(if on { "ON" } else { "OFF" }),
                    ),
            );
        }
    }

    root.into_any_element()
}

pub fn create_page<H: SettingsViewHost>(_app: &H, _cx: &mut Context<H>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .w_full()
        .child(dc_hero("Create Theme", "Build and preview custom DARKCORD purple accent tokens.", _cx, vec![]))
        .child(
            div()
                .flex()
                .flex_row()
                .gap_2()
                .child(dc_stat_card("Accent", "#A855F7", 0xa855f7))
                .child(dc_stat_card("Bright", "#C084FC", 0xc084fc))
                .child(dc_stat_card("Deep", "#7C3AED", 0x7c3aed)),
        )
        .into_any_element()
}

pub fn backup_page<H: SettingsViewHost>(_app: &H, cx: &mut Context<H>) -> AnyElement {
    let copy_btn = div()
        .id("dc-backup-export")
        .px_3()
        .py_1()
        .rounded_md()
        .bg(rgb(0x7c3aed))
        .text_xs()
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(rgb(0xffffff))
        .cursor_pointer()
        .on_click(cx.listener(|_a, _, _, cx| {
            let p = DarkcordConfig::default_path();
            let raw = std::fs::read_to_string(&p).unwrap_or_else(|_| "{}".into());
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(raw));
            cx.notify();
        }))
        .child("Copy Config Backup");
    div()
        .flex()
        .flex_col()
        .gap_3()
        .w_full()
        .child(dc_hero("Backup & Restore", format!("Config file: {}", DarkcordConfig::default_path().display()), cx, vec![copy_btn.into_any_element()]))
        .child(div().p_3().rounded_md().bg(rgb(0x14111c)).border_1().border_color(rgb(0x2b233d)).text_xs().text_color(rgb(0xb4a9cf)).child("Export your entire darkcord-plugins.json configuration to clipboard for backup or migration between machines."))
        .into_any_element()
}

pub fn sync_page<H: SettingsViewHost>(_app: &H, cx: &mut Context<H>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .w_full()
        .child(dc_hero("Sync", "Cross-device DARKCORD settings & badge synchronization.", cx, vec![]))
        .child(dc_toggle_row("dc-sync-enabled", "Enable Settings Sync", "Keep plugin toggles and config synced locally.", "settingsSync", "enabled", false, cx))
        .into_any_element()
}

pub fn language_page<H: SettingsViewHost>(_app: &H, cx: &mut Context<H>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .w_full()
        .child(dc_hero("Language", "DARKCORD interface language and translation defaults.", cx, vec![]))
        .child(div().p_3().rounded_md().bg(rgb(0x14111c)).border_1().border_color(rgb(0x2b233d)).text_xs().text_color(rgb(0xb4a9cf)).child("Uses Phoenix's active locale. Configure Translate plugin target language inside the Plugins tab."))
        .into_any_element()
}

fn dc_icons_dir() -> std::path::PathBuf {
    let dir = phoenix_darkcord::darkcord_data_dir().join("icons");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[cfg(target_os = "windows")]
fn dc_pick_icon_file() -> Option<std::path::PathBuf> {
    let ps = "Add-Type -AssemblyName System.Windows.Forms; $f = New-Object System.Windows.Forms.OpenFileDialog; $f.Title = 'Import Custom Icon'; $f.Filter = 'Image Files (*.png;*.ico;*.svg;*.webp;*.jpg)|*.png;*.ico;*.svg;*.webp;*.jpg|All Files (*.*)|*.*'; if ($f.ShowDialog() -eq 'OK') { Write-Output $f.FileName }";
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-STA", "-Command", ps])
        .output()
        .ok()?;
    let path_str = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if path_str.is_empty() { None } else { Some(std::path::PathBuf::from(path_str)) }
}

#[cfg(not(target_os = "windows"))]
fn dc_pick_icon_file() -> Option<std::path::PathBuf> {
    None
}

pub fn icon_page<H: SettingsViewHost>(_app: &H, cx: &mut Context<H>) -> AnyElement {
    let icons_dir = dc_icons_dir();
    let (active_preset, active_custom) = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        (
            c.get_str("appIcon", "preset", "DARKCORD Purple"),
            c.get_str("appIcon", "selectedCustom", ""),
        )
    };
    let mut custom_files: Vec<String> = std::fs::read_dir(&icons_dir)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let p = e.path();
            if !p.is_file() { return None; }
            let ext = p.extension()?.to_string_lossy().to_ascii_lowercase();
            if matches!(ext.as_str(), "png" | "ico" | "svg" | "webp" | "jpg" | "jpeg") {
                Some(p.file_name()?.to_string_lossy().to_string())
            } else {
                None
            }
        })
        .collect();
    custom_files.sort();

    let import_btn = compact_btn("dc-icon-import", "Import Custom Icon", BtnKind::Primary)
        .on_click(cx.listener(|_, _, _, cx| {
            if let Some(src) = dc_pick_icon_file() {
                if let Some(fname) = src.file_name() {
                    let dst = dc_icons_dir().join(fname);
                    if std::fs::copy(&src, &dst).is_ok() {
                        let name_s = fname.to_string_lossy().to_string();
                        let mut h = phoenix_darkcord::host().write();
                        h.config_mut().set_value("appIcon", "selectedCustom", serde_json::json!(name_s));
                        h.config_mut().set_value("appIcon", "preset", serde_json::json!("Custom"));
                        let _ = h.save_config();
                    }
                }
            }
            cx.notify();
        }))
        .into_any_element();

    let copy_btn = compact_btn("dc-icon-copy-dir", "Copy Folder Path", BtnKind::Secondary)
        .on_click({
            let path_s = icons_dir.display().to_string();
            cx.listener(move |_, _, _, cx| {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(path_s.clone()));
                cx.notify();
            })
        })
        .into_any_element();

    let reload_btn = compact_btn("dc-icon-reload", "Reload", BtnKind::Secondary)
        .on_click(cx.listener(|_, _, _, cx| cx.notify()))
        .into_any_element();

    let reset_btn = compact_btn("dc-icon-reset", "Reset Default", BtnKind::Secondary)
        .on_click(cx.listener(|_, _, _, cx| {
            let mut h = phoenix_darkcord::host().write();
            h.config_mut().set_value("appIcon", "selectedCustom", serde_json::json!(""));
            h.config_mut().set_value("appIcon", "preset", serde_json::json!("DARKCORD Purple"));
            let _ = h.save_config();
            cx.notify();
        }))
        .into_any_element();

    let presets: &[(&str, u32, &str)] = &[
        ("Default", 0x5865f2, "Classic blurple"),
        ("DARKCORD Purple", 0x7c3aed, "DARKCORD signature violet"),
        ("AMOLED", 0x09090b, "Pure black stealth"),
        ("Crimson", 0xdc2626, "Deep ruby red"),
        ("Neon Cyan", 0x06b6d4, "Electric cyan glow"),
        ("Gold", 0xd97706, "Premium amber gold"),
        ("Mono", 0x52525b, "Minimal slate monochrome"),
    ];

    let mut preset_row = div().flex().flex_wrap().gap_2();
    for (idx_p, (pname, phex, pdesc)) in presets.iter().enumerate() {
        let is_sel = active_custom.is_empty() && active_preset == *pname;
        let pname_s = (*pname).to_string();
        preset_row = preset_row.child(
            div()
                .id(("dc-icon-preset", idx_p))
                .w(gpui::px(158.))
                .p_3()
                .rounded_lg()
                .bg(if is_sel { rgb(0x211936) } else { rgb(0x15121f) })
                .border_1()
                .border_color(if is_sel { rgb(0xa855f7) } else { rgb(0x2b233d) })
                .flex()
                .items_center()
                .gap_2()
                .cursor_pointer()
                .hover(|s| s.border_color(rgb(0x7c3aed)))
                .child(
                    div()
                        .w(gpui::px(28.))
                        .h(gpui::px(28.))
                        .rounded_md()
                        .flex_none()
                        .bg(rgb(*phex))
                        .border_1()
                        .border_color(rgb(0xffffff22)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .child(div().text_xs().font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(0xf5f2ff)).text_ellipsis().child(*pname))
                        .child(div().text_xs().text_color(rgb(0x9e97b0)).text_ellipsis().child(*pdesc)),
                )
                .on_click(cx.listener(move |_, _, _, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    h.config_mut().set_value("appIcon", "selectedCustom", serde_json::json!(""));
                    h.config_mut().set_value("appIcon", "preset", serde_json::json!(pname_s));
                    let _ = h.save_config();
                    cx.notify();
                })),
        );
    }

    let mut custom_list = div().flex().flex_col().gap_2();
    if custom_files.is_empty() {
        custom_list = custom_list.child(
            div()
                .p_3()
                .rounded_lg()
                .bg(rgb(0x15121f))
                .border_1()
                .border_color(rgb(0x2b233d))
                .text_xs()
                .text_color(rgb(0x9e97b0))
                .child(format!("No custom icons imported yet. Click 'Import Custom Icon' or place .png/.ico/.svg/.webp files in {}", icons_dir.display())),
        );
    } else {
        for (i, fname) in custom_files.iter().enumerate() {
            let is_active = active_custom == *fname;
            let fn_use = fname.clone();
            let fn_del = fname.clone();
            custom_list = custom_list.child(
                div()
                    .w_full()
                    .p_3()
                    .rounded_lg()
                    .bg(if is_active { rgb(0x211936) } else { rgb(0x15121f) })
                    .border_1()
                    .border_color(if is_active { rgb(0xa855f7) } else { rgb(0x2b233d) })
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(div().text_xs().font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(0xf5f2ff)).text_ellipsis().child(fname.clone()))
                            .child(div().text_xs().text_color(if is_active { rgb(0xc084fc) } else { rgb(0x9e97b0) }).child(if is_active { "Active custom icon" } else { "Imported custom icon" })),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                compact_btn(("dc-icon-use", i), if is_active { "Active" } else { "Use" }, if is_active { BtnKind::Active } else { BtnKind::Primary })
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        let mut h = phoenix_darkcord::host().write();
                                        h.config_mut().set_value("appIcon", "selectedCustom", serde_json::json!(fn_use));
                                        h.config_mut().set_value("appIcon", "preset", serde_json::json!("Custom"));
                                        let _ = h.save_config();
                                        cx.notify();
                                    })),
                            )
                            .child(
                                compact_btn(("dc-icon-del", i), "Remove", BtnKind::Secondary)
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        let _ = std::fs::remove_file(dc_icons_dir().join(&fn_del));
                                        let mut h = phoenix_darkcord::host().write();
                                        if h.config().get_str("appIcon", "selectedCustom", "") == fn_del {
                                            h.config_mut().set_value("appIcon", "selectedCustom", serde_json::json!(""));
                                            h.config_mut().set_value("appIcon", "preset", serde_json::json!("DARKCORD Purple"));
                                            let _ = h.save_config();
                                        }
                                        cx.notify();
                                    })),
                            ),
                    ),
            );
        }
    }

    let active_label = if !active_custom.is_empty() { active_custom } else { active_preset };
    div()
        .flex()
        .flex_col()
        .gap_3()
        .w_full()
        .child(dc_hero("Icon", "Choose a built-in app icon or import your own .png / .ico / .svg / .webp icon.", cx, vec![import_btn, copy_btn, reload_btn, reset_btn]))
        .child(
            div()
                .flex()
                .flex_row()
                .gap_2()
                .child(dc_stat_card("Active Icon", active_label, 0xa855f7))
                .child(dc_stat_card("Custom Imported", custom_files.len().to_string(), 0x22c55e)),
        )
        .child(div().text_xs().font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(0xc4bdd6)).child("Preset Icons"))
        .child(preset_row)
        .child(div().text_xs().font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(0xc4bdd6)).child("Imported Custom Icons"))
        .child(custom_list)
        .into_any_element()
}

pub fn performance_page<H: SettingsViewHost>(_app: &H, cx: &mut Context<H>) -> AnyElement {
    let (loaded, enabled_cnt, profile) = {
        let h = phoenix_darkcord::host().read();
        let loaded = h.plugins().len();
        let enabled_cnt = h.config().enabled.values().filter(|&&v| v).count();
        let profile = h.config().get_str("performance", "profile", "Balanced");
        (loaded, enabled_cnt, profile)
    };

    let clear_logs_btn = compact_btn("dc-perf-clear-logs", "Clear Message Logs", BtnKind::Secondary)
        .on_click(cx.listener(|_, _, _, cx| {
            phoenix_darkcord::clear_message_logs();
            cx.notify();
        }))
        .into_any_element();

    let profiles = ["Balanced", "Performance", "Minimal", "Ultra"];
    let mut prof_row = div().flex().flex_wrap().gap_2();
    for (i, pr) in profiles.iter().enumerate() {
        let is_sel = profile == *pr;
        let pr_s = (*pr).to_string();
        prof_row = prof_row.child(
            compact_btn(("dc-perf-prof", i), *pr, if is_sel { BtnKind::Primary } else { BtnKind::Secondary })
                .on_click(cx.listener(move |_, _, _, cx| {
                    let mut h = phoenix_darkcord::host().write();
                    h.config_mut().set_value("performance", "profile", serde_json::json!(pr_s));
                    match pr_s.as_str() {
                        "Ultra" => {
                            h.config_mut().set_value("performance", "reduceAnimations", serde_json::json!(true));
                            h.config_mut().set_value("performance", "lowMemory", serde_json::json!(true));
                            h.config_mut().set_value("performance", "limitBlur", serde_json::json!(true));
                            h.config_mut().set_value("performance", "lazyMedia", serde_json::json!(true));
                        }
                        "Minimal" => {
                            h.config_mut().set_value("performance", "reduceAnimations", serde_json::json!(true));
                            h.config_mut().set_value("performance", "limitBlur", serde_json::json!(true));
                        }
                        "Balanced" => {
                            h.config_mut().set_value("performance", "reduceAnimations", serde_json::json!(false));
                            h.config_mut().set_value("performance", "lowMemory", serde_json::json!(false));
                            h.config_mut().set_value("performance", "limitBlur", serde_json::json!(false));
                        }
                        _ => {}
                    }
                    let _ = h.save_config();
                    cx.notify();
                })),
        );
    }

    div()
        .flex()
        .flex_col()
        .gap_3()
        .w_full()
        .child(dc_hero("Performance", "Native Rust/GPUI runtime metrics, profiles, and resource optimizations.", cx, vec![clear_logs_btn]))
        .child(
            div()
                .flex()
                .flex_row()
                .gap_2()
                .child(dc_stat_card("Runtime", "Native Rust", 0x22c55e))
                .child(dc_stat_card("Plugins Loaded", loaded.to_string(), 0xa855f7))
                .child(dc_stat_card("Plugins Enabled", enabled_cnt.to_string(), 0xc084fc))
                .child(dc_stat_card("Renderer", "GPUI GPU", 0x3b82f6)),
        )
        .child(div().text_xs().font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(0xc4bdd6)).child("Optimization Profile"))
        .child(prof_row)
        .child(div().text_xs().font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(0xc4bdd6)).child("Runtime Controls"))
        .child(dc_toggle_row("dc-perf-hw", "Hardware Acceleration", "Use GPU acceleration for rendering and video decoding.", "performance", "hardwareAccel", true, cx))
        .child(dc_toggle_row("dc-perf-anim", "Reduce Animations", "Minimize UI motion and transitions for faster response.", "performance", "reduceAnimations", false, cx))
        .child(dc_toggle_row("dc-perf-mem", "Low Memory Mode", "Aggressively prune cached media and inactive channel data.", "performance", "lowMemory", false, cx))
        .child(dc_toggle_row("dc-perf-idle", "Disable Idle Polling", "Pause background presence/polling updates when minimized.", "performance", "disableIdlePolling", false, cx))
        .child(dc_toggle_row("dc-perf-lazy", "Lazy Load Media", "Defer image and GIF decoding until scrolled into view.", "performance", "lazyMedia", true, cx))
        .child(dc_toggle_row("dc-perf-analytics", "Disable Analytics", "Suppress telemetry and client analytics events.", "performance", "disableAnalytics", true, cx))
        .child(dc_toggle_row("dc-perf-cache", "Compact Message Cache", "Keep fewer historical messages resident in RAM.", "performance", "compactCache", false, cx))
        .child(dc_toggle_row("dc-perf-blur", "Limit Background Blur", "Reduce translucent blur passes on lower-end GPUs.", "performance", "limitBlur", false, cx))
        .into_any_element()
}

pub fn scanner_page<H: SettingsViewHost>(_app: &H, cx: &mut Context<H>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .w_full()
        .child(dc_hero("Scanner", "Mutual friends & mutual server scanner (mutualScanner).", cx, vec![]))
        .child(dc_toggle_row("dc-scanner-on", "Enable Mutual Scanner", "Track mutual guilds and friends across cached Discord profiles.", "mutualScanner", "enabled", true, cx))
        .into_any_element()
}

pub fn stereo_page<H: SettingsViewHost>(_app: &H, cx: &mut Context<H>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .w_full()
        .child(dc_hero("Stereo", "Stereo audio & Opus voice tuning controls (stereoInstaller).", cx, vec![]))
        .child(dc_toggle_row("dc-stereo-on", "Enable Stereo Mode", "Request stereo voice encoding when supported by the voice session.", "stereoInstaller", "enabled", false, cx))
        .into_any_element()
}
