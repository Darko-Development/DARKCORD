use crate::DarkcordPlugin;

pub struct DynamicIslandeParityPlugin;
impl DarkcordPlugin for DynamicIslandeParityPlugin {
    fn id(&self) -> &'static str { "DynamicIslande" }
    fn name(&self) -> &'static str { "DynamicIslande" }
    fn description(&self) -> &'static str { "Adds a Dynamic Island for Spotify, SoundCord, calls, screen sharing, and notifications." }
}

pub struct PrevNamesParityPlugin;
impl DarkcordPlugin for PrevNamesParityPlugin {
    fn id(&self) -> &'static str { "PrevNames" }
    fn name(&self) -> &'static str { "PrevNames" }
    fn description(&self) -> &'static str { "Shows the username history of a user. Right-click → PrevNames." }
}

pub struct SaveThemParityPlugin;
impl DarkcordPlugin for SaveThemParityPlugin {
    fn id(&self) -> &'static str { "SaveThem" }
    fn name(&self) -> &'static str { "SaveThem" }
    fn description(&self) -> &'static str { "Allows you to save users with profile backups and a reason, directly from context menus." }
}

pub struct SecureBookmarksParityPlugin;
impl DarkcordPlugin for SecureBookmarksParityPlugin {
    fn id(&self) -> &'static str { "SecureBookmarks" }
    fn name(&self) -> &'static str { "SecureBookmarks" }
    fn description(&self) -> &'static str { "Saves encrypted message bookmarks from the message context menu." }
}

pub struct SmoothTypeParityPlugin;
impl DarkcordPlugin for SmoothTypeParityPlugin {
    fn id(&self) -> &'static str { "SmoothType" }
    fn name(&self) -> &'static str { "SmoothType" }
    fn description(&self) -> &'static str { "Transition Delay (ms)" }
}

pub struct BulkFriendRemoveParityPlugin;
impl DarkcordPlugin for BulkFriendRemoveParityPlugin {
    fn id(&self) -> &'static str { "bulkFriendRemove" }
    fn name(&self) -> &'static str { "BulkFriendRemove" }
    fn description(&self) -> &'static str { "Delete multiple friends at once." }
}

pub struct CompactModeParityPlugin;
impl DarkcordPlugin for CompactModeParityPlugin {
    fn id(&self) -> &'static str { "compactMode" }
    fn name(&self) -> &'static str { "CompactMode" }
    fn description(&self) -> &'static str { "Hides all Darkcord plugin buttons and replaces them with a single compact toggle icon. Click the icon to restore all buttons." }
}

pub struct CreateThemeParityPlugin;
impl DarkcordPlugin for CreateThemeParityPlugin {
    fn id(&self) -> &'static str { "createTheme" }
    fn name(&self) -> &'static str { "CreateTheme" }
    fn description(&self) -> &'static str { "Create Theme UI — registered via settings.tsx" }
}

pub struct CustomProfileParityPlugin;
impl DarkcordPlugin for CustomProfileParityPlugin {
    fn id(&self) -> &'static str { "customProfile" }
    fn name(&self) -> &'static str { "Second Account?" }
    fn description(&self) -> &'static str { "Visually customize your Discord profile (username, PFP, banner, badges, bio...) — persistent, only visible to you." }
}

pub struct CustomStreamParityPlugin;
impl DarkcordPlugin for CustomStreamParityPlugin {
    fn id(&self) -> &'static str { "customStream" }
    fn name(&self) -> &'static str { "Default" }
    fn description(&self) -> &'static str { "Use custom preview instead of screen capture" }
}

pub struct DarkcordTutorialParityPlugin;
impl DarkcordPlugin for DarkcordTutorialParityPlugin {
    fn id(&self) -> &'static str { "darkcordTutorial" }
    fn name(&self) -> &'static str { "DarkcordTutorial" }
    fn description(&self) -> &'static str { "Shows a first-run guided tutorial for Darkcord features." }
}

pub struct DoubleCallParityPlugin;
impl DarkcordPlugin for DoubleCallParityPlugin {
    fn id(&self) -> &'static str { "doubleCall" }
    fn name(&self) -> &'static str { "DoubleCall" }
    fn description(&self) -> &'static str { "Join two voice channels simultaneously with your own account." }
}

pub struct DoubleEmojiParityPlugin;
impl DarkcordPlugin for DoubleEmojiParityPlugin {
    fn id(&self) -> &'static str { "doubleEmoji" }
    fn name(&self) -> &'static str { "DoubleEmoji" }
    fn description(&self) -> &'static str { "Keeps the emoji picker open on click and highlights selected emojis with a blue border." }
}

pub struct EquicordToolboxParityPlugin;
impl DarkcordPlugin for EquicordToolboxParityPlugin {
    fn id(&self) -> &'static str { "equicordToolbox" }
    fn name(&self) -> &'static str { "EquicordToolbox" }
    fn description(&self) -> &'static str { "Show the plugins menu in the toolbox" }
}

pub struct EventLogsParityPlugin;
impl DarkcordPlugin for EventLogsParityPlugin {
    fn id(&self) -> &'static str { "eventLogs" }
    fn name(&self) -> &'static str { "EventLogs" }
    fn description(&self) -> &'static str { "Logs deleted/edited messages, friends, pings, etc. Open via Discord Header Bar." }
}

pub struct ExportDMParityPlugin;
impl DarkcordPlugin for ExportDMParityPlugin {
    fn id(&self) -> &'static str { "exportDM" }
    fn name(&self) -> &'static str { "ExportDM" }
    fn description(&self) -> &'static str { "Exports your DMs with messages, images, videos, audio, links, embeds, stickers, reactions in TXT/JSON/CSV/MD/HTML." }
}

pub struct FakeDMParityPlugin;
impl DarkcordPlugin for FakeDMParityPlugin {
    fn id(&self) -> &'static str { "fakeDM" }
    fn name(&self) -> &'static str { "Unknown User" }
    fn description(&self) -> &'static str { "Injects fake local messages into a DM or group DM. Button in the text bar. Persists across restarts." }
}

pub struct FakePermParityPlugin;
impl DarkcordPlugin for FakePermParityPlugin {
    fn id(&self) -> &'static str { "fakePerm" }
    fn name(&self) -> &'static str { "FakePerm" }
    fn description(&self) -> &'static str { "Visually simulates moderation options in the right-click menu. No real action." }
}

pub struct FastDiscordParityPlugin;
impl DarkcordPlugin for FastDiscordParityPlugin {
    fn id(&self) -> &'static str { "fastDiscord" }
    fn name(&self) -> &'static str { "FastDiscord" }
    fn description(&self) -> &'static str { "Disable spring animations in the UI (buttons, modals, transitions)" }
}

pub struct GhostClientParityPlugin;
impl DarkcordPlugin for GhostClientParityPlugin {
    fn id(&self) -> &'static str { "ghostClient" }
    fn name(&self) -> &'static str { "GhostClient" }
    fn description(&self) -> &'static str { "Discord ghost accounts — left-click to enable/disable, right-click to configure." }
}

pub struct HypeSquadChangerParityPlugin;
impl DarkcordPlugin for HypeSquadChangerParityPlugin {
    fn id(&self) -> &'static str { "hypeSquadChanger" }
    fn name(&self) -> &'static str { "Bravery" }
    fn description(&self) -> &'static str { "Allows changing your HypeSquad house (Bravery, Brilliance, Balance) or leaving HypeSquad directly from Discord user profile settings panel or plugin settings." }
}

pub struct IconViewerParityPlugin;
impl DarkcordPlugin for IconViewerParityPlugin {
    fn id(&self) -> &'static str { "iconViewer" }
    fn name(&self) -> &'static str { "IconViewer" }
    fn description(&self) -> &'static str { "Adds a new tab to settings to preview all icons." }
}

pub struct ImageZoomParityPlugin;
impl DarkcordPlugin for ImageZoomParityPlugin {
    fn id(&self) -> &'static str { "imageZoom" }
    fn name(&self) -> &'static str { "ImageZoom" }
    fn description(&self) -> &'static str { "Whether to save zoom and lens size values" }
}

pub struct LeaveAllServersParityPlugin;
impl DarkcordPlugin for LeaveAllServersParityPlugin {
    fn id(&self) -> &'static str { "leaveAllServers" }
    fn name(&self) -> &'static str { "LeaveAllServers" }
    fn description(&self) -> &'static str { "Do not show or select servers you own" }
}

pub struct LiveWallpaperParityPlugin;
impl DarkcordPlugin for LiveWallpaperParityPlugin {
    fn id(&self) -> &'static str { "liveWallpaper" }
    fn name(&self) -> &'static str { "LiveWallpaper" }
    fn description(&self) -> &'static str { "Wallpaper opacity (0 = invisible, 0.5 = max)" }
}

pub struct LoginWithTokenParityPlugin;
impl DarkcordPlugin for LoginWithTokenParityPlugin {
    fn id(&self) -> &'static str { "loginWithToken" }
    fn name(&self) -> &'static str { "LoginWithToken" }
    fn description(&self) -> &'static str { "Adds a" }
}

pub struct MacOsButtonsParityPlugin;
impl DarkcordPlugin for MacOsButtonsParityPlugin {
    fn id(&self) -> &'static str { "macOsButtons" }
    fn name(&self) -> &'static str { "MacOsButtons" }
    fn description(&self) -> &'static str { "Replaces Windows buttons with macOS-style buttons — red, yellow, green." }
}

pub struct MemberCountParityPlugin;
impl DarkcordPlugin for MemberCountParityPlugin {
    fn id(&self) -> &'static str { "memberCount" }
    fn name(&self) -> &'static str { "MemberCount" }
    fn description(&self) -> &'static str { "Show member count on the server tooltip" }
}

pub struct MessageLoggerParityPlugin;
impl DarkcordPlugin for MessageLoggerParityPlugin {
    fn id(&self) -> &'static str { "messageLogger" }
    fn name(&self) -> &'static str { "MessageLogger" }
    fn description(&self) -> &'static str { "The style of deleted messages" }
}

pub struct MusicControlsParityPlugin;
impl DarkcordPlugin for MusicControlsParityPlugin {
    fn id(&self) -> &'static str { "musicControls" }
    fn name(&self) -> &'static str { "MusicControls" }
    fn description(&self) -> &'static str { "Music Controls and Lyrics for multiple services" }
}

pub struct NsfwGateBypassParityPlugin;
impl DarkcordPlugin for NsfwGateBypassParityPlugin {
    fn id(&self) -> &'static str { "nsfwGateBypass" }
    fn name(&self) -> &'static str { "NSFWGateBypass" }
    fn description(&self) -> &'static str { "Forces" }
}

pub struct OptimisationsParityPlugin;
impl DarkcordPlugin for OptimisationsParityPlugin {
    fn id(&self) -> &'static str { "optimisations" }
    fn name(&self) -> &'static str { "UI Optimisations" }
    fn description(&self) -> &'static str { "Disable Discord interface spring animations (buttons, modals, etc.)" }
}

pub struct PasscodeLockParityPlugin;
impl DarkcordPlugin for PasscodeLockParityPlugin {
    fn id(&self) -> &'static str { "passcodeLock" }
    fn name(&self) -> &'static str { "User" }
    fn description(&self) -> &'static str { "Protect Discord with a passcode." }
}

pub struct PrivateBrowserParityPlugin;
impl DarkcordPlugin for PrivateBrowserParityPlugin {
    fn id(&self) -> &'static str { "privateBrowser" }
    fn name(&self) -> &'static str { "PrivateBrowser" }
    fn description(&self) -> &'static str { "Save browsing data (history, passwords, connections...)" }
}

pub struct QxChatParityPlugin;
impl DarkcordPlugin for QxChatParityPlugin {
    fn id(&self) -> &'static str { "qxChat" }
    fn name(&self) -> &'static str { "QxChat" }
    fn description(&self) -> &'static str { "A 100% encrypted messaging app directly within Discord." }
}

pub struct ResetTheServerParityPlugin;
impl DarkcordPlugin for ResetTheServerParityPlugin {
    fn id(&self) -> &'static str { "resetTheServer" }
    fn name(&self) -> &'static str { "ResetTheServer" }
    fn description(&self) -> &'static str { "Right-click any server where you are Admin/Owner to open a Freshstart/Reset GUI with auto-backup, double confirmation, live member ID caching, one-click Restore, unban all, and invite DMs." }
}

pub struct ServerClonerParityPlugin;
impl DarkcordPlugin for ServerClonerParityPlugin {
    fn id(&self) -> &'static str { "serverCloner" }
    fn name(&self) -> &'static str { "ServerCloner" }
    fn description(&self) -> &'static str { "Clone an entire server (channels, roles, permissions, icon, emojis, embeds) to a server where you have ADMIN permission. Can be opened from server context menu." }
}

pub struct ShowHiddenChannelsParityPlugin;
impl DarkcordPlugin for ShowHiddenChannelsParityPlugin {
    fn id(&self) -> &'static str { "showHiddenChannels" }
    fn name(&self) -> &'static str { "ShowHiddenChannels" }
    fn description(&self) -> &'static str { "The style used to display hidden channels." }
}

pub struct SoundPadParityPlugin;
impl DarkcordPlugin for SoundPadParityPlugin {
    fn id(&self) -> &'static str { "soundPad" }
    fn name(&self) -> &'static str { "SoundPad" }
    fn description(&self) -> &'static str { "Volume sent through the selected audio device." }
}

pub struct SoundcloudPlayerParityPlugin;
impl DarkcordPlugin for SoundcloudPlayerParityPlugin {
    fn id(&self) -> &'static str { "soundcloudPlayer" }
    fn name(&self) -> &'static str { "SoundCord" }
    fn description(&self) -> &'static str { "Show listening activity status (like Spotify)" }
}

pub struct SpatialAudioParityPlugin;
impl DarkcordPlugin for SpatialAudioParityPlugin {
    fn id(&self) -> &'static str { "spatialAudio" }
    fn name(&self) -> &'static str { "SpatialAudio" }
    fn description(&self) -> &'static str { "Positions voice participants on a 2D canvas and spatializes their audio with HRTF." }
}

pub struct StealthModeParityPlugin;
impl DarkcordPlugin for StealthModeParityPlugin {
    fn id(&self) -> &'static str { "stealthMode" }
    fn name(&self) -> &'static str { "StealthMode" }
    fn description(&self) -> &'static str { "Hides all plugin buttons without disabling them. Shortcut: Ctrl+Shift+H. The toggle is in Darkcord Settings." }
}

pub struct StereoInstallerDesktopParityPlugin;
impl DarkcordPlugin for StereoInstallerDesktopParityPlugin {
    fn id(&self) -> &'static str { "stereoInstaller.desktop" }
    fn name(&self) -> &'static str { "StereoInstaller" }
    fn description(&self) -> &'static str { "DARKCORD plugin stereoInstaller.desktop" }
}

pub struct TokenImporterParityPlugin;
impl DarkcordPlugin for TokenImporterParityPlugin {
    fn id(&self) -> &'static str { "tokenImporter" }
    fn name(&self) -> &'static str { "TokenImporter" }
    fn description(&self) -> &'static str { "Automatically scan local Discord installations for tokens on startup (Windows only)" }
}

pub struct UncompressedImagesParityPlugin;
impl DarkcordPlugin for UncompressedImagesParityPlugin {
    fn id(&self) -> &'static str { "uncompressedImages" }
    fn name(&self) -> &'static str { "UncompressedImages" }
    fn description(&self) -> &'static str { "Hijacks client media caching to load full lossless images directly from CDN instead of compressed low-res thumbnails." }
}

pub struct UserAreaTweaksParityPlugin;
impl DarkcordPlugin for UserAreaTweaksParityPlugin {
    fn id(&self) -> &'static str { "userAreaTweaks" }
    fn name(&self) -> &'static str { "UserAreaTweaks" }
    fn description(&self) -> &'static str { "Creates an elegant floating dock for Darkcord plugins using pure CSS, preventing overlap and crashes." }
}

pub struct VoiceDownloadParityPlugin;
impl DarkcordPlugin for VoiceDownloadParityPlugin {
    fn id(&self) -> &'static str { "voiceDownload" }
    fn name(&self) -> &'static str { "VoiceDownload" }
    fn description(&self) -> &'static str { "Adds a download to voice messages. (Opens a new browser tab)" }
}

pub struct WhosWatchingParityPlugin;
impl DarkcordPlugin for WhosWatchingParityPlugin {
    fn id(&self) -> &'static str { "whosWatching" }
    fn name(&self) -> &'static str { "WhosWatching" }
    fn description(&self) -> &'static str { "Show spectators under screenshare panel" }
}

pub struct WordBombParityPlugin;
impl DarkcordPlugin for WordBombParityPlugin {
    fn id(&self) -> &'static str { "wordBomb" }
    fn name(&self) -> &'static str { "WordBomb" }
    fn description(&self) -> &'static str { "BombParty/WordBomb assistant with persistent overlay, integrated AI and alphabet track." }
}

pub struct YoutubePlayerParityPlugin;
impl DarkcordPlugin for YoutubePlayerParityPlugin {
    fn id(&self) -> &'static str { "youtubePlayer" }
    fn name(&self) -> &'static str { "youtubePlayer" }
    fn description(&self) -> &'static str { "Adds a YouTube button next to the QxChat button" }
}

pub fn parity_plugins() -> Vec<Box<dyn DarkcordPlugin>> {
    vec![
        Box::new(DynamicIslandeParityPlugin),
        Box::new(PrevNamesParityPlugin),
        Box::new(SaveThemParityPlugin),
        Box::new(SecureBookmarksParityPlugin),
        Box::new(SmoothTypeParityPlugin),
        Box::new(BulkFriendRemoveParityPlugin),
        Box::new(CompactModeParityPlugin),
        Box::new(CreateThemeParityPlugin),
        Box::new(CustomProfileParityPlugin),
        Box::new(CustomStreamParityPlugin),
        Box::new(DarkcordTutorialParityPlugin),
        Box::new(DoubleCallParityPlugin),
        Box::new(DoubleEmojiParityPlugin),
        Box::new(EquicordToolboxParityPlugin),
        Box::new(EventLogsParityPlugin),
        Box::new(ExportDMParityPlugin),
        Box::new(FakeDMParityPlugin),
        Box::new(FakePermParityPlugin),
        Box::new(FastDiscordParityPlugin),
        Box::new(GhostClientParityPlugin),
        Box::new(HypeSquadChangerParityPlugin),
        Box::new(IconViewerParityPlugin),
        Box::new(ImageZoomParityPlugin),
        Box::new(LeaveAllServersParityPlugin),
        Box::new(LiveWallpaperParityPlugin),
        Box::new(LoginWithTokenParityPlugin),
        Box::new(MacOsButtonsParityPlugin),
        Box::new(MemberCountParityPlugin),
        Box::new(MessageLoggerParityPlugin),
        Box::new(MusicControlsParityPlugin),
        Box::new(NsfwGateBypassParityPlugin),
        Box::new(OptimisationsParityPlugin),
        Box::new(PasscodeLockParityPlugin),
        Box::new(PrivateBrowserParityPlugin),
        Box::new(QxChatParityPlugin),
        Box::new(ResetTheServerParityPlugin),
        Box::new(ServerClonerParityPlugin),
        Box::new(ShowHiddenChannelsParityPlugin),
        Box::new(SoundPadParityPlugin),
        Box::new(SoundcloudPlayerParityPlugin),
        Box::new(SpatialAudioParityPlugin),
        Box::new(StealthModeParityPlugin),
        Box::new(StereoInstallerDesktopParityPlugin),
        Box::new(TokenImporterParityPlugin),
        Box::new(UncompressedImagesParityPlugin),
        Box::new(UserAreaTweaksParityPlugin),
        Box::new(VoiceDownloadParityPlugin),
        Box::new(WhosWatchingParityPlugin),
        Box::new(WordBombParityPlugin),
        Box::new(YoutubePlayerParityPlugin),
    ]
}
