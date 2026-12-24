use crate::DarkcordPlugin;

pub struct AutoZipperStdPlugin;
impl DarkcordPlugin for AutoZipperStdPlugin {
    fn id(&self) -> &'static str { "autoZipper" }
    fn name(&self) -> &'static str { "AutoZipper" }
    fn description(&self) -> &'static str { "Comma-separated list of file extensions to auto-zip (e.g., .psd,.blend,.exe,.dmg)" }
}

pub struct BannersEverywhereStdPlugin;
impl DarkcordPlugin for BannersEverywhereStdPlugin {
    fn id(&self) -> &'static str { "bannersEverywhere" }
    fn name(&self) -> &'static str { "BannersEverywhere" }
    fn description(&self) -> &'static str { "Animate banners" }
}

pub struct BetterActivitiesStdPlugin;
impl DarkcordPlugin for BetterActivitiesStdPlugin {
    fn id(&self) -> &'static str { "betterActivities" }
    fn name(&self) -> &'static str { "BetterActivities" }
    fn description(&self) -> &'static str { "Shows activity icons in the member list and allows showing all activities" }
}

pub struct BetterAudioPlayerDesktopStdPlugin;
impl DarkcordPlugin for BetterAudioPlayerDesktopStdPlugin {
    fn id(&self) -> &'static str { "betterAudioPlayer.desktop" }
    fn name(&self) -> &'static str { "BetterAudioPlayer" }
    fn description(&self) -> &'static str { "Enable oscilloscope visualizer." }
}

pub struct BetterBanReasonsStdPlugin;
impl DarkcordPlugin for BetterBanReasonsStdPlugin {
    fn id(&self) -> &'static str { "betterBanReasons" }
    fn name(&self) -> &'static str { "BetterBanReasons" }
    fn description(&self) -> &'static str { "Your custom reasons" }
}

pub struct BetterBlockedUsersStdPlugin;
impl DarkcordPlugin for BetterBlockedUsersStdPlugin {
    fn id(&self) -> &'static str { "betterBlockedUsers" }
    fn name(&self) -> &'static str { "BetterBlockedUsers" }
    fn description(&self) -> &'static str { "Allows you to search in blocked users list and makes names selectable in settings." }
}

pub struct BetterInvitesStdPlugin;
impl DarkcordPlugin for BetterInvitesStdPlugin {
    fn id(&self) -> &'static str { "betterInvites" }
    fn name(&self) -> &'static str { "BetterInvites" }
    fn description(&self) -> &'static str { "See invites expiration date, view inviter profile and preview servers before joining by clicking the name" }
}

pub struct BetterRoleContextStdPlugin;
impl DarkcordPlugin for BetterRoleContextStdPlugin {
    fn id(&self) -> &'static str { "betterRoleContext" }
    fn name(&self) -> &'static str { "BetterRoleContext" }
    fn description(&self) -> &'static str { "File format to use when viewing role icons" }
}

pub struct BetterSettingsStdPlugin;
impl DarkcordPlugin for BetterSettingsStdPlugin {
    fn id(&self) -> &'static str { "betterSettings" }
    fn name(&self) -> &'static str { "BetterSettings" }
    fn description(&self) -> &'static str { "Disable the crossfade animation" }
}

pub struct BetterYoutubeEmbedsDesktopStdPlugin;
impl DarkcordPlugin for BetterYoutubeEmbedsDesktopStdPlugin {
    fn id(&self) -> &'static str { "betterYoutubeEmbeds.desktop" }
    fn name(&self) -> &'static str { "BetterYouTubeEmbeds" }
    fn description(&self) -> &'static str { "Restore videos blocked from displaying in Discord, for example by UMG" }
}

pub struct BiggerStreamPreviewStdPlugin;
impl DarkcordPlugin for BiggerStreamPreviewStdPlugin {
    fn id(&self) -> &'static str { "biggerStreamPreview" }
    fn name(&self) -> &'static str { "BiggerStreamPreview" }
    fn description(&self) -> &'static str { "This plugin allows you to enlarge stream previews" }
}

pub struct BlockKeywordsStdPlugin;
impl DarkcordPlugin for BlockKeywordsStdPlugin {
    fn id(&self) -> &'static str { "blockKeywords" }
    fn name(&self) -> &'static str { "BlockKeywords" }
    fn description(&self) -> &'static str { "Comma-separated list of words to block" }
}

pub struct ChannelBadgesStdPlugin;
impl DarkcordPlugin for ChannelBadgesStdPlugin {
    fn id(&self) -> &'static str { "channelBadges" }
    fn name(&self) -> &'static str { "ChannelBadges" }
    fn description(&self) -> &'static str { "Adds badges to channels based on their type" }
}

pub struct CharacterCounterStdPlugin;
impl DarkcordPlugin for CharacterCounterStdPlugin {
    fn id(&self) -> &'static str { "characterCounter" }
    fn name(&self) -> &'static str { "CharacterCounter" }
    fn description(&self) -> &'static str { "Enable yellow/red colouring as you get closer to the character limit" }
}

pub struct ClientThemeStdPlugin;
impl DarkcordPlugin for ClientThemeStdPlugin {
    fn id(&self) -> &'static str { "clientTheme" }
    fn name(&self) -> &'static str { "ClientTheme" }
    fn description(&self) -> &'static str { "Recreation of the old client theme experiment. Add a color to your Discord client theme" }
}

pub struct ConsoleShortcutsStdPlugin;
impl DarkcordPlugin for ConsoleShortcutsStdPlugin {
    fn id(&self) -> &'static str { "consoleShortcuts" }
    fn name(&self) -> &'static str { "ConsoleShortcuts" }
    fn description(&self) -> &'static str { "Adds shorter Aliases for many things on the window. Run `shortcutList` for a list." }
}

pub struct ContentWarningStdPlugin;
impl DarkcordPlugin for ContentWarningStdPlugin {
    fn id(&self) -> &'static str { "contentWarning" }
    fn name(&self) -> &'static str { "ContentWarning" }
    fn description(&self) -> &'static str { "Only show trigger content on click instead of hover" }
}

pub struct CopyFileContentsStdPlugin;
impl DarkcordPlugin for CopyFileContentsStdPlugin {
    fn id(&self) -> &'static str { "copyFileContents" }
    fn name(&self) -> &'static str { "CopyFileContents" }
    fn description(&self) -> &'static str { "Adds a button to text file attachments to copy their contents" }
}

pub struct CopyStickerLinksStdPlugin;
impl DarkcordPlugin for CopyStickerLinksStdPlugin {
    fn id(&self) -> &'static str { "copyStickerLinks" }
    fn name(&self) -> &'static str { "CopyStickerLinks" }
    fn description(&self) -> &'static str { "Adds the ability to copy & open Sticker links" }
}

pub struct CursorBuddyStdPlugin;
impl DarkcordPlugin for CursorBuddyStdPlugin {
    fn id(&self) -> &'static str { "cursorBuddy" }
    fn name(&self) -> &'static str { "CursorBuddy" }
    fn description(&self) -> &'static str { "Pick a cursor buddy" }
}

pub struct CustomRPCStdPlugin;
impl DarkcordPlugin for CustomRPCStdPlugin {
    fn id(&self) -> &'static str { "customRPC" }
    fn name(&self) -> &'static str { "CustomRPC" }
    fn description(&self) -> &'static str { "Add a fully customisable Rich Presence (Game status) to your Discord profile" }
}

pub struct CustomSoundsStdPlugin;
impl DarkcordPlugin for CustomSoundsStdPlugin {
    fn id(&self) -> &'static str { "customSounds" }
    fn name(&self) -> &'static str { "CustomSounds" }
    fn description(&self) -> &'static str { "Customize Discord" }
}

pub struct CustomTimestampsStdPlugin;
impl DarkcordPlugin for CustomTimestampsStdPlugin {
    fn id(&self) -> &'static str { "customTimestamps" }
    fn name(&self) -> &'static str { "CustomTimestamps" }
    fn description(&self) -> &'static str { "Customize the timestamp formats" }
}

pub struct CustomUserColorsStdPlugin;
impl DarkcordPlugin for CustomUserColorsStdPlugin {
    fn id(&self) -> &'static str { "customUserColors" }
    fn name(&self) -> &'static str { "CustomUserColors" }
    fn description(&self) -> &'static str { "Users with custom colors defined will have their name in the dm list colored" }
}

pub struct DearrowStdPlugin;
impl DarkcordPlugin for DearrowStdPlugin {
    fn id(&self) -> &'static str { "dearrow" }
    fn name(&self) -> &'static str { "Dearrow" }
    fn description(&self) -> &'static str { "Hides the Dearrow button from YouTube embeds" }
}

pub struct DeclutterStdPlugin;
impl DarkcordPlugin for DeclutterStdPlugin {
    fn id(&self) -> &'static str { "declutter" }
    fn name(&self) -> &'static str { "Declutter" }
    fn description(&self) -> &'static str { "Remove avatar decorations." }
}

pub struct DiscordDevBannerStdPlugin;
impl DarkcordPlugin for DiscordDevBannerStdPlugin {
    fn id(&self) -> &'static str { "discordDevBanner" }
    fn name(&self) -> &'static str { "DiscordDevBanner" }
    fn description(&self) -> &'static str { "Enables the Discord developer banner, in which displays the build-ID" }
}

pub struct DraftNavigatorStdPlugin;
impl DarkcordPlugin for DraftNavigatorStdPlugin {
    fn id(&self) -> &'static str { "draftNavigator" }
    fn name(&self) -> &'static str { "DraftNavigator" }
    fn description(&self) -> &'static str { "Search unsent drafts, preview their text, and jump to the channel." }
}

pub struct DragFavoriteEmotesStdPlugin;
impl DarkcordPlugin for DragFavoriteEmotesStdPlugin {
    fn id(&self) -> &'static str { "dragFavoriteEmotes" }
    fn name(&self) -> &'static str { "DragFavoriteEmotes" }
    fn description(&self) -> &'static str { "Adds the ability to change the order of your favourite emotes" }
}

pub struct EditUsersStdPlugin;
impl DarkcordPlugin for EditUsersStdPlugin {
    fn id(&self) -> &'static str { "editUsers" }
    fn name(&self) -> &'static str { "EditUsers" }
    fn description(&self) -> &'static str { "Customize how users appear in your Discord client." }
}

pub struct EquissantStdPlugin;
impl DarkcordPlugin for EquissantStdPlugin {
    fn id(&self) -> &'static str { "equissant" }
    fn name(&self) -> &'static str { "Equissant" }
    fn description(&self) -> &'static str { "amount of clicks to trigger crossant" }
}

pub struct ExperimentsStdPlugin;
impl DarkcordPlugin for ExperimentsStdPlugin {
    fn id(&self) -> &'static str { "experiments" }
    fn name(&self) -> &'static str { "Experiments" }
    fn description(&self) -> &'static str { "Change the Help (?) toolbar button (top right in chat) to Discord" }
}

pub struct ExportMessagesStdPlugin;
impl DarkcordPlugin for ExportMessagesStdPlugin {
    fn id(&self) -> &'static str { "exportMessages" }
    fn name(&self) -> &'static str { "ExportMessages" }
    fn description(&self) -> &'static str { "Open the exported file in the default file handler after export" }
}

pub struct FakeProfileThemesStdPlugin;
impl DarkcordPlugin for FakeProfileThemesStdPlugin {
    fn id(&self) -> &'static str { "fakeProfileThemes" }
    fn name(&self) -> &'static str { "FakeProfileThemes" }
    fn description(&self) -> &'static str { "Default color source if both are present" }
}

pub struct FavGifSearchStdPlugin;
impl DarkcordPlugin for FavGifSearchStdPlugin {
    fn id(&self) -> &'static str { "favGifSearch" }
    fn name(&self) -> &'static str { "FavoriteGifSearch" }
    fn description(&self) -> &'static str { "The part of the url you want to search" }
}

pub struct FileUploadStdPlugin;
impl DarkcordPlugin for FileUploadStdPlugin {
    fn id(&self) -> &'static str { "fileUpload" }
    fn name(&self) -> &'static str { "FileUpload" }
    fn description(&self) -> &'static str { "Upload images and videos to file hosting services like Zipline and Nest" }
}

pub struct FindReplyStdPlugin;
impl DarkcordPlugin for FindReplyStdPlugin {
    fn id(&self) -> &'static str { "findReply" }
    fn name(&self) -> &'static str { "FindReply" }
    fn description(&self) -> &'static str { "Will also search for messages that @ the author directly" }
}

pub struct FontLoaderStdPlugin;
impl DarkcordPlugin for FontLoaderStdPlugin {
    fn id(&self) -> &'static str { "fontLoader" }
    fn name(&self) -> &'static str { "FontLoader" }
    fn description(&self) -> &'static str { "Currently selected font" }
}

pub struct FriendCodesStdPlugin;
impl DarkcordPlugin for FriendCodesStdPlugin {
    fn id(&self) -> &'static str { "friendCodes" }
    fn name(&self) -> &'static str { "FriendCodes" }
    fn description(&self) -> &'static str { "Generate FriendCodes to easily add friends" }
}

pub struct FriendTagsStdPlugin;
impl DarkcordPlugin for FriendTagsStdPlugin {
    fn id(&self) -> &'static str { "friendTags" }
    fn name(&self) -> &'static str { "FriendTags" }
    fn description(&self) -> &'static str { "The tag configuration component" }
}

pub struct FriendsSinceStdPlugin;
impl DarkcordPlugin for FriendsSinceStdPlugin {
    fn id(&self) -> &'static str { "friendsSince" }
    fn name(&self) -> &'static str { "FriendsSince" }
    fn description(&self) -> &'static str { "Shows when you became friends with someone in the user popout" }
}

pub struct FriendshipRanksStdPlugin;
impl DarkcordPlugin for FriendshipRanksStdPlugin {
    fn id(&self) -> &'static str { "friendshipRanks" }
    fn name(&self) -> &'static str { "FriendshipRanks" }
    fn description(&self) -> &'static str { "Your friendship is just starting" }
}

pub struct FullVcPfpStdPlugin;
impl DarkcordPlugin for FullVcPfpStdPlugin {
    fn id(&self) -> &'static str { "fullVcPfp" }
    fn name(&self) -> &'static str { "FullVCPFP" }
    fn description(&self) -> &'static str { "Makes avatars take up the entire vc tile" }
}

pub struct GhostedStdPlugin;
impl DarkcordPlugin for GhostedStdPlugin {
    fn id(&self) -> &'static str { "ghosted" }
    fn name(&self) -> &'static str { "Ghosted" }
    fn description(&self) -> &'static str { "Show the ghost counter at the top of the server list" }
}

pub struct GifMakerStdPlugin;
impl DarkcordPlugin for GifMakerStdPlugin {
    fn id(&self) -> &'static str { "gifMaker" }
    fn name(&self) -> &'static str { "GifMaker" }
    fn description(&self) -> &'static str { "Maximum auto-fit width." }
}

pub struct GithubReposStdPlugin;
impl DarkcordPlugin for GithubReposStdPlugin {
    fn id(&self) -> &'static str { "githubRepos" }
    fn name(&self) -> &'static str { "GitHubRepos" }
    fn description(&self) -> &'static str { "Show repository stars" }
}

pub struct GlobalBadgesStdPlugin;
impl DarkcordPlugin for GlobalBadgesStdPlugin {
    fn id(&self) -> &'static str { "globalBadges" }
    fn name(&self) -> &'static str { "GlobalBadges" }
    fn description(&self) -> &'static str { "Adds global badges from other client mods" }
}

pub struct GuildPickerDumperStdPlugin;
impl DarkcordPlugin for GuildPickerDumperStdPlugin {
    fn id(&self) -> &'static str { "guildPickerDumper" }
    fn name(&self) -> &'static str { "GuildPickerDumper" }
    fn description(&self) -> &'static str { "Context menu to dump and download a server" }
}

pub struct HideServersStdPlugin;
impl DarkcordPlugin for HideServersStdPlugin {
    fn id(&self) -> &'static str { "hideServers" }
    fn name(&self) -> &'static str { "HideServers" }
    fn description(&self) -> &'static str { "Allows you to hide servers from the guild list and quick switcher by right clicking them" }
}

pub struct IdleAutoRestartStdPlugin;
impl DarkcordPlugin for IdleAutoRestartStdPlugin {
    fn id(&self) -> &'static str { "idleAutoRestart" }
    fn name(&self) -> &'static str { "IdleAutoRestart" }
    fn description(&self) -> &'static str { "Enable automatic restart after idle" }
}

pub struct JumpscareStdPlugin;
impl DarkcordPlugin for JumpscareStdPlugin {
    fn id(&self) -> &'static str { "jumpscare" }
    fn name(&self) -> &'static str { "Jumpscare" }
    fn description(&self) -> &'static str { "Sets the image url of the jumpscare" }
}

pub struct KeyboardNavigationStdPlugin;
impl DarkcordPlugin for KeyboardNavigationStdPlugin {
    fn id(&self) -> &'static str { "keyboardNavigation" }
    fn name(&self) -> &'static str { "KeyboardNavigation" }
    fn description(&self) -> &'static str { "The hotkey to open the command palette." }
}

pub struct KeyboardSoundsStdPlugin;
impl DarkcordPlugin for KeyboardSoundsStdPlugin {
    fn id(&self) -> &'static str { "keyboardSounds" }
    fn name(&self) -> &'static str { "KeyboardSounds" }
    fn description(&self) -> &'static str { "Volume of the keyboard sounds." }
}

pub struct KeywordNotifyStdPlugin;
impl DarkcordPlugin for KeywordNotifyStdPlugin {
    fn id(&self) -> &'static str { "keywordNotify" }
    fn name(&self) -> &'static str { "KeywordNotify" }
    fn description(&self) -> &'static str { "Ignore messages from bots" }
}

pub struct LimitlessScreenshareStdPlugin;
impl DarkcordPlugin for LimitlessScreenshareStdPlugin {
    fn id(&self) -> &'static str { "limitlessScreenshare" }
    fn name(&self) -> &'static str { "LimitlessScreenshare" }
    fn description(&self) -> &'static str { "Adds a slider for screenshare resolution and fps." }
}

pub struct MarkdownTablesStdPlugin;
impl DarkcordPlugin for MarkdownTablesStdPlugin {
    fn id(&self) -> &'static str { "markdownTables" }
    fn name(&self) -> &'static str { "MarkdownTables" }
    fn description(&self) -> &'static str { "Render GitHub-style markdown tables in Discord messages." }
}

pub struct MediaPlaybackSpeedStdPlugin;
impl DarkcordPlugin for MediaPlaybackSpeedStdPlugin {
    fn id(&self) -> &'static str { "mediaPlaybackSpeed" }
    fn name(&self) -> &'static str { "MediaPlaybackSpeed" }
    fn description(&self) -> &'static str { "Voice messages" }
}

pub struct MentionAvatarsStdPlugin;
impl DarkcordPlugin for MentionAvatarsStdPlugin {
    fn id(&self) -> &'static str { "mentionAvatars" }
    fn name(&self) -> &'static str { "MentionAvatars" }
    fn description(&self) -> &'static str { "Whether the the @ symbol should be displayed on user mentions" }
}

pub struct MessageColorsStdPlugin;
impl DarkcordPlugin for MessageColorsStdPlugin {
    fn id(&self) -> &'static str { "messageColors" }
    fn name(&self) -> &'static str { "MessageColors" }
    fn description(&self) -> &'static str { "Displays color codes like #FF0042 inside of messages" }
}

pub struct MessagePeekStdPlugin;
impl DarkcordPlugin for MessagePeekStdPlugin {
    fn id(&self) -> &'static str { "messagePeek" }
    fn name(&self) -> &'static str { "MessagePeek" }
    fn description(&self) -> &'static str { "Hide message previews and timestamps for muted DMs and group chats." }
}

pub struct MessageTranslateStdPlugin;
impl DarkcordPlugin for MessageTranslateStdPlugin {
    fn id(&self) -> &'static str { "messageTranslate" }
    fn name(&self) -> &'static str { "MessageTranslate" }
    fn description(&self) -> &'static str { "Auto translate messages to your language with caching, per-channel toggles, and more options." }
}

pub struct MiddleClickTweaksStdPlugin;
impl DarkcordPlugin for MiddleClickTweaksStdPlugin {
    fn id(&self) -> &'static str { "middleClickTweaks" }
    fn name(&self) -> &'static str { "MiddleClickTweaks" }
    fn description(&self) -> &'static str { "Prevent middle clicking on these content types from opening them." }
}

pub struct MoreQuickReactionsStdPlugin;
impl DarkcordPlugin for MoreQuickReactionsStdPlugin {
    fn id(&self) -> &'static str { "moreQuickReactions" }
    fn name(&self) -> &'static str { "MoreQuickReactions" }
    fn description(&self) -> &'static str { "Number of reactions (0-42)" }
}

pub struct MutualGroupDMsStdPlugin;
impl DarkcordPlugin for MutualGroupDMsStdPlugin {
    fn id(&self) -> &'static str { "mutualGroupDMs" }
    fn name(&self) -> &'static str { "MutualGroupDMs" }
    fn description(&self) -> &'static str { "Shows mutual group dms in profiles" }
}

pub struct PictureInPictureStdPlugin;
impl DarkcordPlugin for PictureInPictureStdPlugin {
    fn id(&self) -> &'static str { "pictureInPicture" }
    fn name(&self) -> &'static str { "PictureInPicture" }
    fn description(&self) -> &'static str { "Whether to make the PiP video loop or not" }
}

pub struct PlainFolderIconStdPlugin;
impl DarkcordPlugin for PlainFolderIconStdPlugin {
    fn id(&self) -> &'static str { "plainFolderIcon" }
    fn name(&self) -> &'static str { "PlainFolderIcon" }
    fn description(&self) -> &'static str { "Dont show the small guild icons in folders" }
}

pub struct ProfileSetsStdPlugin;
impl DarkcordPlugin for ProfileSetsStdPlugin {
    fn id(&self) -> &'static str { "profileSets" }
    fn name(&self) -> &'static str { "ProfileSets" }
    fn description(&self) -> &'static str { "Avatar size in preset list." }
}

pub struct QuickThemeSwitcherDiscordDesktopStdPlugin;
impl DarkcordPlugin for QuickThemeSwitcherDiscordDesktopStdPlugin {
    fn id(&self) -> &'static str { "quickThemeSwitcher.discordDesktop" }
    fn name(&self) -> &'static str { "QuickThemeSwitcher" }
    fn description(&self) -> &'static str { "Include local themes" }
}

pub struct QuoterStdPlugin;
impl DarkcordPlugin for QuoterStdPlugin {
    fn id(&self) -> &'static str { "quoter" }
    fn name(&self) -> &'static str { "Quoter" }
    fn description(&self) -> &'static str { "Font for quote text (author/username always use M PLUS Rounded 1c)" }
}

pub struct ReadAllNotificationsButtonStdPlugin;
impl DarkcordPlugin for ReadAllNotificationsButtonStdPlugin {
    fn id(&self) -> &'static str { "readAllNotificationsButton" }
    fn name(&self) -> &'static str { "ReadAllNotificationsButton" }
    fn description(&self) -> &'static str { "Show a small text button instead of a server list icon" }
}

pub struct RemixStdPlugin;
impl DarkcordPlugin for RemixStdPlugin {
    fn id(&self) -> &'static str { "remix" }
    fn name(&self) -> &'static str { "RemixRevived" }
    fn description(&self) -> &'static str { "Revives Remix and breings it to Desktop" }
}

pub struct RepeatMessagesStdPlugin;
impl DarkcordPlugin for RepeatMessagesStdPlugin {
    fn id(&self) -> &'static str { "repeatMessages" }
    fn name(&self) -> &'static str { "RepeatMessages" }
    fn description(&self) -> &'static str { "Allows you to repeat messages quickly. If you hold shift while clicking the Repeat option, it will reply to the message." }
}

pub struct ReplaceGoogleSearchStdPlugin;
impl DarkcordPlugin for ReplaceGoogleSearchStdPlugin {
    fn id(&self) -> &'static str { "replaceGoogleSearch" }
    fn name(&self) -> &'static str { "ReplaceGoogleSearch" }
    fn description(&self) -> &'static str { "Name of the custom search engine" }
}

pub struct ReplyTimestampStdPlugin;
impl DarkcordPlugin for ReplyTimestampStdPlugin {
    fn id(&self) -> &'static str { "replyTimestamp" }
    fn name(&self) -> &'static str { "ReplyTimestamp" }
    fn description(&self) -> &'static str { "Shows a timestamp on replied-message previews" }
}

pub struct RevealAllSpoilersStdPlugin;
impl DarkcordPlugin for RevealAllSpoilersStdPlugin {
    fn id(&self) -> &'static str { "revealAllSpoilers" }
    fn name(&self) -> &'static str { "RevealAllSpoilers" }
    fn description(&self) -> &'static str { "Reveal all spoilers in a message by Ctrl-clicking a spoiler, or in the chat with Ctrl+Shift-click" }
}

pub struct RichMagnetLinksStdPlugin;
impl DarkcordPlugin for RichMagnetLinksStdPlugin {
    fn id(&self) -> &'static str { "richMagnetLinks" }
    fn name(&self) -> &'static str { "RichMagnetLinks" }
    fn description(&self) -> &'static str { "Renders magnet links like message links" }
}

pub struct RpcEditorStdPlugin;
impl DarkcordPlugin for RpcEditorStdPlugin {
    fn id(&self) -> &'static str { "rpcEditor" }
    fn name(&self) -> &'static str { "RPCEditor" }
    fn description(&self) -> &'static str { "Edit the type and content of any Rich Presence" }
}

pub struct SekaiStickersStdPlugin;
impl DarkcordPlugin for SekaiStickersStdPlugin {
    fn id(&self) -> &'static str { "sekaiStickers" }
    fn name(&self) -> &'static str { "SekaiStickers" }
    fn description(&self) -> &'static str { "Auto close modal when done" }
}

pub struct ServerInfoStdPlugin;
impl DarkcordPlugin for ServerInfoStdPlugin {
    fn id(&self) -> &'static str { "serverInfo" }
    fn name(&self) -> &'static str { "ServerInfo" }
    fn description(&self) -> &'static str { "Username or if applicable Display Name" }
}

pub struct ServerListIndicatorsStdPlugin;
impl DarkcordPlugin for ServerListIndicatorsStdPlugin {
    fn id(&self) -> &'static str { "serverListIndicators" }
    fn name(&self) -> &'static str { "ServerListIndicators" }
    fn description(&self) -> &'static str { "Mode" }
}

pub struct ServerSearchStdPlugin;
impl DarkcordPlugin for ServerSearchStdPlugin {
    fn id(&self) -> &'static str { "serverSearch" }
    fn name(&self) -> &'static str { "ServerSearch" }
    fn description(&self) -> &'static str { "Navigate your servers better with a quick search button" }
}

pub struct ShikiCodeblocksDesktopStdPlugin;
impl DarkcordPlugin for ShikiCodeblocksDesktopStdPlugin {
    fn id(&self) -> &'static str { "shikiCodeblocks.desktop" }
    fn name(&self) -> &'static str { "ShikiCodeblocks" }
    fn description(&self) -> &'static str { "Brings vscode-style codeblocks into Discord, powered by Shiki" }
}

pub struct ShowConnectionsStdPlugin;
impl DarkcordPlugin for ShowConnectionsStdPlugin {
    fn id(&self) -> &'static str { "showConnections" }
    fn name(&self) -> &'static str { "ShowConnections" }
    fn description(&self) -> &'static str { "Icon size (px)" }
}

pub struct ShowTimeoutDurationStdPlugin;
impl DarkcordPlugin for ShowTimeoutDurationStdPlugin {
    fn id(&self) -> &'static str { "showTimeoutDuration" }
    fn name(&self) -> &'static str { "ShowTimeoutDuration" }
    fn description(&self) -> &'static str { "How to display the timeout duration" }
}

pub struct SidebarChatStdPlugin;
impl DarkcordPlugin for SidebarChatStdPlugin {
    fn id(&self) -> &'static str { "sidebarChat" }
    fn name(&self) -> &'static str { "ForumChannel" }
    fn description(&self) -> &'static str { "Open a channel or DM as a sidebar or a popout." }
}

pub struct SnowfallStdPlugin;
impl DarkcordPlugin for SnowfallStdPlugin {
    fn id(&self) -> &'static str { "snowfall" }
    fn name(&self) -> &'static str { "Snowfall" }
    fn description(&self) -> &'static str { "Change the type of snow displayed (Affects performance)." }
}

pub struct SortFriendRequestsStdPlugin;
impl DarkcordPlugin for SortFriendRequestsStdPlugin {
    fn id(&self) -> &'static str { "sortFriendRequests" }
    fn name(&self) -> &'static str { "SortFriends" }
    fn description(&self) -> &'static str { "Show dates on friend requests" }
}

pub struct StatusPresetsStdPlugin;
impl DarkcordPlugin for StatusPresetsStdPlugin {
    fn id(&self) -> &'static str { "statusPresets" }
    fn name(&self) -> &'static str { "StatusPresets" }
    fn description(&self) -> &'static str { "Status Presets" }
}

pub struct StickerBlockerStdPlugin;
impl DarkcordPlugin for StickerBlockerStdPlugin {
    fn id(&self) -> &'static str { "stickerBlocker" }
    fn name(&self) -> &'static str { "StickerBlocker" }
    fn description(&self) -> &'static str { "Whether to show a snazzy cat gif" }
}

pub struct TiktokTTSStdPlugin;
impl DarkcordPlugin for TiktokTTSStdPlugin {
    fn id(&self) -> &'static str { "tiktokTTS" }
    fn name(&self) -> &'static str { "TiktokTTS" }
    fn description(&self) -> &'static str { "Playback volume" }
}

pub struct TimezonesStdPlugin;
impl DarkcordPlugin for TimezonesStdPlugin {
    fn id(&self) -> &'static str { "timezones" }
    fn name(&self) -> &'static str { "Timezones" }
    fn description(&self) -> &'static str { "Show your own timezone in profiles and message headers" }
}

pub struct ToggleVideoBindStdPlugin;
impl DarkcordPlugin for ToggleVideoBindStdPlugin {
    fn id(&self) -> &'static str { "toggleVideoBind" }
    fn name(&self) -> &'static str { "ToggleVideoBind" }
    fn description(&self) -> &'static str { "The key to toggle webcam when pressed." }
}

pub struct TypingIndicatorStdPlugin;
impl DarkcordPlugin for TypingIndicatorStdPlugin {
    fn id(&self) -> &'static str { "typingIndicator" }
    fn name(&self) -> &'static str { "TypingIndicator" }
    fn description(&self) -> &'static str { "Whether to show the typing indicator for the currently selected channel" }
}

pub struct TypingTweaksStdPlugin;
impl DarkcordPlugin for TypingTweaksStdPlugin {
    fn id(&self) -> &'static str { "typingTweaks" }
    fn name(&self) -> &'static str { "TypingTweaks" }
    fn description(&self) -> &'static str { "Show avatars in the typing indicator" }
}

pub struct UnitConverterStdPlugin;
impl DarkcordPlugin for UnitConverterStdPlugin {
    fn id(&self) -> &'static str { "unitConverter" }
    fn name(&self) -> &'static str { "UnitConverter" }
    fn description(&self) -> &'static str { "the units you use and want things converted to. defaults to imperial" }
}

pub struct UnreadBadgeCountStdPlugin;
impl DarkcordPlugin for UnreadBadgeCountStdPlugin {
    fn id(&self) -> &'static str { "unreadBadgeCount" }
    fn name(&self) -> &'static str { "UnreadCountBadge" }
    fn description(&self) -> &'static str { "Show unread count on muted channels" }
}

pub struct UrlHighlighterStdPlugin;
impl DarkcordPlugin for UrlHighlighterStdPlugin {
    fn id(&self) -> &'static str { "urlHighlighter" }
    fn name(&self) -> &'static str { "UrlHighlighter" }
    fn description(&self) -> &'static str { "URL patterns to highlight using glob patterns." }
}

pub struct UserpfpStdPlugin;
impl DarkcordPlugin for UserpfpStdPlugin {
    fn id(&self) -> &'static str { "userpfp" }
    fn name(&self) -> &'static str { "UserPFP" }
    fn description(&self) -> &'static str { "Override server avatars with custom avatars or the default user avatar if no custom avatar is set." }
}

pub struct UsrbgStdPlugin;
impl DarkcordPlugin for UsrbgStdPlugin {
    fn id(&self) -> &'static str { "usrbg" }
    fn name(&self) -> &'static str { "USRBG" }
    fn description(&self) -> &'static str { "Banner to use if both Nitro and USRBG banners are present" }
}

pub struct VcPanelSettingsStdPlugin;
impl DarkcordPlugin for VcPanelSettingsStdPlugin {
    fn id(&self) -> &'static str { "vcPanelSettings" }
    fn name(&self) -> &'static str { "VCPanelSettings" }
    fn description(&self) -> &'static str { "Automatically uncollapse voice settings by default" }
}

pub struct VoiceButtonsStdPlugin;
impl DarkcordPlugin for VoiceButtonsStdPlugin {
    fn id(&self) -> &'static str { "voiceButtons" }
    fn name(&self) -> &'static str { "VoiceButtons" }
    fn description(&self) -> &'static str { "Quickly DM, mute, or deafen any user right from the voice-call panel." }
}

pub struct VoiceMessageTranscriberDesktopStdPlugin;
impl DarkcordPlugin for VoiceMessageTranscriberDesktopStdPlugin {
    fn id(&self) -> &'static str { "voiceMessageTranscriber.desktop" }
    fn name(&self) -> &'static str { "VoiceMessageTranscriber" }
    fn description(&self) -> &'static str { "On-device transcriptions for voice messages powered by Whisper" }
}

pub struct WebContextMenusWebStdPlugin;
impl DarkcordPlugin for WebContextMenusWebStdPlugin {
    fn id(&self) -> &'static str { "webContextMenus.web" }
    fn name(&self) -> &'static str { "WebContextMenus" }
    fn description(&self) -> &'static str { "Add back the Discord context menus for images, links and the chat input bar" }
}

pub struct WebKeybindsWebStdPlugin;
impl DarkcordPlugin for WebKeybindsWebStdPlugin {
    fn id(&self) -> &'static str { "webKeybinds.web" }
    fn name(&self) -> &'static str { "WebKeybinds" }
    fn description(&self) -> &'static str { "Re-adds keybinds missing in the web version of Discord: ctrl+t, ctrl+shift+t, ctrl+tab, ctrl+shift+tab, ctrl+1-9, ctrl+,. Only works fully on Vesktop/Legcord, not inside your browser" }
}

pub struct WebpackTarballStdPlugin;
impl DarkcordPlugin for WebpackTarballStdPlugin {
    fn id(&self) -> &'static str { "webpackTarball" }
    fn name(&self) -> &'static str { "WebpackTarball" }
    fn description(&self) -> &'static str { "Include patched modules" }
}

pub struct WhitelistedEmojisStdPlugin;
impl DarkcordPlugin for WhitelistedEmojisStdPlugin {
    fn id(&self) -> &'static str { "whitelistedEmojis" }
    fn name(&self) -> &'static str { "Whitelisted Emojis" }
    fn description(&self) -> &'static str { "Hide default Unicode emojis from the autocomplete unless whitelisted." }
}

pub struct WigglyTextStdPlugin;
impl DarkcordPlugin for WigglyTextStdPlugin {
    fn id(&self) -> &'static str { "wigglyText" }
    fn name(&self) -> &'static str { "WigglyText" }
    fn description(&self) -> &'static str { "Animation intensity in px" }
}

pub struct ZipPreviewStdPlugin;
impl DarkcordPlugin for ZipPreviewStdPlugin {
    fn id(&self) -> &'static str { "zipPreview" }
    fn name(&self) -> &'static str { "ZipPreview" }
    fn description(&self) -> &'static str { "Previews ZIP contents inside file attachments." }
}

pub fn std_parity_plugins() -> Vec<Box<dyn DarkcordPlugin>> {
    vec![
        Box::new(AutoZipperStdPlugin),
        Box::new(BannersEverywhereStdPlugin),
        Box::new(BetterActivitiesStdPlugin),
        Box::new(BetterAudioPlayerDesktopStdPlugin),
        Box::new(BetterBanReasonsStdPlugin),
        Box::new(BetterBlockedUsersStdPlugin),
        Box::new(BetterInvitesStdPlugin),
        Box::new(BetterRoleContextStdPlugin),
        Box::new(BetterSettingsStdPlugin),
        Box::new(BetterYoutubeEmbedsDesktopStdPlugin),
        Box::new(BiggerStreamPreviewStdPlugin),
        Box::new(BlockKeywordsStdPlugin),
        Box::new(ChannelBadgesStdPlugin),
        Box::new(CharacterCounterStdPlugin),
        Box::new(ClientThemeStdPlugin),
        Box::new(ConsoleShortcutsStdPlugin),
        Box::new(ContentWarningStdPlugin),
        Box::new(CopyFileContentsStdPlugin),
        Box::new(CopyStickerLinksStdPlugin),
        Box::new(CursorBuddyStdPlugin),
        Box::new(CustomRPCStdPlugin),
        Box::new(CustomSoundsStdPlugin),
        Box::new(CustomTimestampsStdPlugin),
        Box::new(CustomUserColorsStdPlugin),
        Box::new(DearrowStdPlugin),
        Box::new(DeclutterStdPlugin),
        Box::new(DiscordDevBannerStdPlugin),
        Box::new(DraftNavigatorStdPlugin),
        Box::new(DragFavoriteEmotesStdPlugin),
        Box::new(EditUsersStdPlugin),
        Box::new(EquissantStdPlugin),
        Box::new(ExperimentsStdPlugin),
        Box::new(ExportMessagesStdPlugin),
        Box::new(FakeProfileThemesStdPlugin),
        Box::new(FavGifSearchStdPlugin),
        Box::new(FileUploadStdPlugin),
        Box::new(FindReplyStdPlugin),
        Box::new(FontLoaderStdPlugin),
        Box::new(FriendCodesStdPlugin),
        Box::new(FriendTagsStdPlugin),
        Box::new(FriendsSinceStdPlugin),
        Box::new(FriendshipRanksStdPlugin),
        Box::new(FullVcPfpStdPlugin),
        Box::new(GhostedStdPlugin),
        Box::new(GifMakerStdPlugin),
        Box::new(GithubReposStdPlugin),
        Box::new(GlobalBadgesStdPlugin),
        Box::new(GuildPickerDumperStdPlugin),
        Box::new(HideServersStdPlugin),
        Box::new(IdleAutoRestartStdPlugin),
        Box::new(JumpscareStdPlugin),
        Box::new(KeyboardNavigationStdPlugin),
        Box::new(KeyboardSoundsStdPlugin),
        Box::new(KeywordNotifyStdPlugin),
        Box::new(LimitlessScreenshareStdPlugin),
        Box::new(MarkdownTablesStdPlugin),
        Box::new(MediaPlaybackSpeedStdPlugin),
        Box::new(MentionAvatarsStdPlugin),
        Box::new(MessageColorsStdPlugin),
        Box::new(MessagePeekStdPlugin),
        Box::new(MessageTranslateStdPlugin),
        Box::new(MiddleClickTweaksStdPlugin),
        Box::new(MoreQuickReactionsStdPlugin),
        Box::new(MutualGroupDMsStdPlugin),
        Box::new(PictureInPictureStdPlugin),
        Box::new(PlainFolderIconStdPlugin),
        Box::new(ProfileSetsStdPlugin),
        Box::new(QuickThemeSwitcherDiscordDesktopStdPlugin),
        Box::new(QuoterStdPlugin),
        Box::new(ReadAllNotificationsButtonStdPlugin),
        Box::new(RemixStdPlugin),
        Box::new(RepeatMessagesStdPlugin),
        Box::new(ReplaceGoogleSearchStdPlugin),
        Box::new(ReplyTimestampStdPlugin),
        Box::new(RevealAllSpoilersStdPlugin),
        Box::new(RichMagnetLinksStdPlugin),
        Box::new(RpcEditorStdPlugin),
        Box::new(SekaiStickersStdPlugin),
        Box::new(ServerInfoStdPlugin),
        Box::new(ServerListIndicatorsStdPlugin),
        Box::new(ServerSearchStdPlugin),
        Box::new(ShikiCodeblocksDesktopStdPlugin),
        Box::new(ShowConnectionsStdPlugin),
        Box::new(ShowTimeoutDurationStdPlugin),
        Box::new(SidebarChatStdPlugin),
        Box::new(SnowfallStdPlugin),
        Box::new(SortFriendRequestsStdPlugin),
        Box::new(StatusPresetsStdPlugin),
        Box::new(StickerBlockerStdPlugin),
        Box::new(TiktokTTSStdPlugin),
        Box::new(TimezonesStdPlugin),
        Box::new(ToggleVideoBindStdPlugin),
        Box::new(TypingIndicatorStdPlugin),
        Box::new(TypingTweaksStdPlugin),
        Box::new(UnitConverterStdPlugin),
        Box::new(UnreadBadgeCountStdPlugin),
        Box::new(UrlHighlighterStdPlugin),
        Box::new(UserpfpStdPlugin),
        Box::new(UsrbgStdPlugin),
        Box::new(VcPanelSettingsStdPlugin),
        Box::new(VoiceButtonsStdPlugin),
        Box::new(VoiceMessageTranscriberDesktopStdPlugin),
        Box::new(WebContextMenusWebStdPlugin),
        Box::new(WebKeybindsWebStdPlugin),
        Box::new(WebpackTarballStdPlugin),
        Box::new(WhitelistedEmojisStdPlugin),
        Box::new(WigglyTextStdPlugin),
        Box::new(ZipPreviewStdPlugin),
    ]
}
