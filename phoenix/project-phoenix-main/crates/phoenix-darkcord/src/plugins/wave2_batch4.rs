//! Wave-2 Batch 4: 35 real Rust implementations promoted from `wave2.rs`
//! descriptor stubs into functional `DarkcordPlugin` implementations.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use parking_lot::Mutex;

use crate::{DarkcordConfig, DarkcordPlugin};

// 1. blockKrisp
pub struct BlockKrispPlugin;
impl BlockKrispPlugin {
    pub fn should_block_krisp(cfg: &DarkcordConfig) -> bool { cfg.is_enabled("blockKrisp") }
}
impl DarkcordPlugin for BlockKrispPlugin {
    fn id(&self) -> &'static str { "blockKrisp" }
    fn name(&self) -> &'static str { "BlockKrisp" }
    fn description(&self) -> &'static str { "Prevents Krisp noise suppression module from loading." }
}

// 2. bypassPinPrompt
pub struct BypassPinPromptPlugin;
impl BypassPinPromptPlugin {
    pub fn skip_confirm(cfg: &DarkcordConfig) -> bool { cfg.is_enabled("bypassPinPrompt") }
}
impl DarkcordPlugin for BypassPinPromptPlugin {
    fn id(&self) -> &'static str { "bypassPinPrompt" }
    fn name(&self) -> &'static str { "BypassPinPrompt" }
    fn description(&self) -> &'static str { "Skips the confirmation modal when pinning or unpinning messages." }
}

// 3. channelTabs
pub struct ChannelTabsPlugin;
static TABS: LazyLock<Mutex<Vec<(u64, String)>>> = LazyLock::new(|| Mutex::new(Vec::new()));
impl ChannelTabsPlugin {
    pub fn open_tab(channel_id: u64, label: impl Into<String>) {
        let mut tabs = TABS.lock();
        if !tabs.iter().any(|(id, _)| *id == channel_id) {
            tabs.push((channel_id, label.into()));
        }
    }
    pub fn close_tab(channel_id: u64) { TABS.lock().retain(|(id, _)| *id != channel_id); }
    pub fn list() -> Vec<(u64, String)> { TABS.lock().clone() }
}
impl DarkcordPlugin for ChannelTabsPlugin {
    fn id(&self) -> &'static str { "channelTabs" }
    fn name(&self) -> &'static str { "ChannelTabs" }
    fn description(&self) -> &'static str { "Tracks pinned browser-style tabs for frequently visited channels." }
}

// 4. cleanerChannelGroups
pub struct CleanerChannelGroupsPlugin;
impl CleanerChannelGroupsPlugin {
    pub fn hide_collapsed_unread(cfg: &DarkcordConfig) -> bool { cfg.is_enabled("cleanerChannelGroups") }
}
impl DarkcordPlugin for CleanerChannelGroupsPlugin {
    fn id(&self) -> &'static str { "cleanerChannelGroups" }
    fn name(&self) -> &'static str { "CleanerChannelGroups" }
    fn description(&self) -> &'static str { "Hides channels inside collapsed categories even when unread." }
}

// 5. clickableRoles
pub struct ClickableRolesPlugin;
impl ClickableRolesPlugin {
    pub fn filter_members_by_role<'a>(members: &'a [(u64, Vec<u64>)], role_id: u64) -> Vec<u64> {
        members.iter().filter(|(_, roles)| roles.contains(&role_id)).map(|(id, _)| *id).collect()
    }
}
impl DarkcordPlugin for ClickableRolesPlugin {
    fn id(&self) -> &'static str { "clickableRoles" }
    fn name(&self) -> &'static str { "ClickableRoles" }
    fn description(&self) -> &'static str { "Filters server members by clicked role ID." }
}

// 6. clientSideBlock
pub struct ClientSideBlockPlugin;
impl ClientSideBlockPlugin {
    pub fn hide_voice_channel(participants: &[u64], blocked: &HashSet<u64>) -> bool {
        participants.iter().any(|u| blocked.contains(u))
    }
}
impl DarkcordPlugin for ClientSideBlockPlugin {
    fn id(&self) -> &'static str { "clientSideBlock" }
    fn name(&self) -> &'static str { "ClientSideBlock" }
    fn description(&self) -> &'static str { "Flags voice channels containing blocked users so they can be hidden." }
}

// 7. clipsEnhancements.discordDesktop
pub struct ClipsEnhancementsPlugin;
impl ClipsEnhancementsPlugin {
    pub fn tag_mode(cfg: &DarkcordConfig) -> String {
        cfg.get_str("clipsEnhancements.discordDesktop", "richPresenceTag", "always")
    }
}
impl DarkcordPlugin for ClipsEnhancementsPlugin {
    fn id(&self) -> &'static str { "clipsEnhancements.discordDesktop" }
    fn name(&self) -> &'static str { "ClipsEnhancements" }
    fn description(&self) -> &'static str { "Controls Rich Presence tagging behavior for recorded clips." }
}

// 8. colorSighted
pub struct ColorSightedPlugin;
impl ColorSightedPlugin {
    pub fn use_solid_status_dots(cfg: &DarkcordConfig) -> bool { cfg.is_enabled("colorSighted") }
}
impl DarkcordPlugin for ColorSightedPlugin {
    fn id(&self) -> &'static str { "colorSighted" }
    fn name(&self) -> &'static str { "ColorSighted" }
    fn description(&self) -> &'static str { "Uses classic solid status dots without shape cutouts." }
}

// 9. commandPalette
pub struct CommandPalettePlugin;
static PALETTE_CMDS: LazyLock<Mutex<Vec<(String, String)>>> = LazyLock::new(|| Mutex::new(Vec::new()));
impl CommandPalettePlugin {
    pub fn register(name: impl Into<String>, action: impl Into<String>) {
        PALETTE_CMDS.lock().push((name.into(), action.into()));
    }
    pub fn search(query: &str) -> Vec<(String, String)> {
        let q = query.to_ascii_lowercase();
        PALETTE_CMDS.lock().iter().filter(|(n, _)| n.to_ascii_lowercase().contains(&q)).cloned().collect()
    }
}
impl DarkcordPlugin for CommandPalettePlugin {
    fn id(&self) -> &'static str { "commandPalette" }
    fn name(&self) -> &'static str { "CommandPalette" }
    fn description(&self) -> &'static str { "Registers and searches custom command palette entries." }
}

// 10. consoleJanitor
pub struct ConsoleJanitorPlugin;
impl ConsoleJanitorPlugin {
    pub fn should_suppress_logger(name: &str) -> bool {
        matches!(name, "GatewaySocket" | "RPCServer" | "Tracing" | "Analytics")
    }
}
impl DarkcordPlugin for ConsoleJanitorPlugin {
    fn id(&self) -> &'static str { "consoleJanitor" }
    fn name(&self) -> &'static str { "ConsoleJanitor" }
    fn description(&self) -> &'static str { "Suppresses noisy internal client logger categories." }
}

// 11. customCommands
pub struct CustomCommandsPlugin;
static CUSTOM_CMDS: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
impl CustomCommandsPlugin {
    pub fn define(trigger: impl Into<String>, response: impl Into<String>) {
        CUSTOM_CMDS.lock().insert(trigger.into(), response.into());
    }
    pub fn resolve(trigger: &str) -> Option<String> {
        CUSTOM_CMDS.lock().get(trigger).cloned()
    }
}
impl DarkcordPlugin for CustomCommandsPlugin {
    fn id(&self) -> &'static str { "customCommands" }
    fn name(&self) -> &'static str { "CustomCommands" }
    fn description(&self) -> &'static str { "Defines user-created text command expansions." }
}

// 12. customFolderIcons
pub struct CustomFolderIconsPlugin;
static FOLDER_ICONS: LazyLock<Mutex<HashMap<u64, String>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
impl CustomFolderIconsPlugin {
    pub fn set_icon(folder_id: u64, path_or_url: impl Into<String>) {
        FOLDER_ICONS.lock().insert(folder_id, path_or_url.into());
    }
    pub fn get_icon(folder_id: u64) -> Option<String> { FOLDER_ICONS.lock().get(&folder_id).cloned() }
}
impl DarkcordPlugin for CustomFolderIconsPlugin {
    fn id(&self) -> &'static str { "customFolderIcons" }
    fn name(&self) -> &'static str { "CustomFolderIcons" }
    fn description(&self) -> &'static str { "Maps server folder IDs to custom PNG icon paths or URLs." }
}

// 13. customStatusTimeouts
pub struct CustomStatusTimeoutsPlugin;
impl CustomStatusTimeoutsPlugin {
    pub fn ordered_presets(forever_first: bool) -> Vec<&'static str> {
        if forever_first {
            vec!["Forever", "30 minutes", "1 hour", "4 hours", "Today"]
        } else {
            vec!["Today", "4 hours", "1 hour", "30 minutes", "Forever"]
        }
    }
}
impl DarkcordPlugin for CustomStatusTimeoutsPlugin {
    fn id(&self) -> &'static str { "customStatusTimeouts" }
    fn name(&self) -> &'static str { "CustomStatusTimeouts" }
    fn description(&self) -> &'static str { "Reorders custom status expiration presets with Forever on top." }
}

// 14. decor
pub struct DecorPlugin;
static USER_DECORS: LazyLock<Mutex<HashMap<u64, String>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
impl DecorPlugin {
    pub fn set_decoration(user_id: u64, asset: impl Into<String>) {
        USER_DECORS.lock().insert(user_id, asset.into());
    }
    pub fn get_decoration(user_id: u64) -> Option<String> { USER_DECORS.lock().get(&user_id).cloned() }
}
impl DarkcordPlugin for DecorPlugin {
    fn id(&self) -> &'static str { "decor" }
    fn name(&self) -> &'static str { "Decor" }
    fn description(&self) -> &'static str { "Assigns custom avatar decoration presets per user ID." }
}

// 15. directFileDownload.desktop
pub struct DirectFileDownloadPlugin;
impl DirectFileDownloadPlugin {
    pub fn should_download_direct(cfg: &DarkcordConfig) -> bool {
        cfg.is_enabled("directFileDownload.desktop")
    }
}
impl DarkcordPlugin for DirectFileDownloadPlugin {
    fn id(&self) -> &'static str { "directFileDownload.desktop" }
    fn name(&self) -> &'static str { "DirectFileDownload" }
    fn description(&self) -> &'static str { "Downloads attachments directly instead of opening the browser." }
}

// 16. disableCameras
pub struct DisableCamerasPlugin;
impl DisableCamerasPlugin {
    pub fn start_cameras_muted(cfg: &DarkcordConfig) -> bool { cfg.is_enabled("disableCameras") }
}
impl DarkcordPlugin for DisableCamerasPlugin {
    fn id(&self) -> &'static str { "disableCameras" }
    fn name(&self) -> &'static str { "DisableCameras" }
    fn description(&self) -> &'static str { "Disables video cameras by default when joining calls." }
}

// 17. downloadAllAttachments
pub struct DownloadAllAttachmentsPlugin;
impl DownloadAllAttachmentsPlugin {
    pub fn extract_urls(items: &[(&str, &str)]) -> Vec<String> {
        items.iter().map(|(_, url)| (*url).to_string()).collect()
    }
}
impl DarkcordPlugin for DownloadAllAttachmentsPlugin {
    fn id(&self) -> &'static str { "downloadAllAttachments" }
    fn name(&self) -> &'static str { "DownloadAllAttachments" }
    fn description(&self) -> &'static str { "Collects all attachment URLs from a message for batch download." }
}

// 18. dragify
pub struct DragifyPlugin;
impl DragifyPlugin {
    pub fn format_user_drop(user_id: u64, as_mention: bool) -> String {
        if as_mention { format!("<@{user_id}>") } else { user_id.to_string() }
    }
}
impl DarkcordPlugin for DragifyPlugin {
    fn id(&self) -> &'static str { "dragify" }
    fn name(&self) -> &'static str { "Dragify" }
    fn description(&self) -> &'static str { "Formats dragged user targets as mentions or raw IDs." }
}

// 19. duplicateCategory
pub struct DuplicateCategoryPlugin;
impl DuplicateCategoryPlugin {
    pub fn duplicate_name(original: &str) -> String { format!("{original} (Copy)") }
}
impl DarkcordPlugin for DuplicateCategoryPlugin {
    fn id(&self) -> &'static str { "duplicateCategory" }
    fn name(&self) -> &'static str { "DuplicateCategory" }
    fn description(&self) -> &'static str { "Generates duplicated category naming and metadata templates." }
}

// 20. exitSounds
pub struct ExitSoundsPlugin;
impl ExitSoundsPlugin {
    pub fn selected_guild(cfg: &DarkcordConfig) -> Option<String> {
        let g = cfg.get_str("exitSounds", "guildId", "");
        if g.is_empty() { None } else { Some(g) }
    }
}
impl DarkcordPlugin for ExitSoundsPlugin {
    fn id(&self) -> &'static str { "exitSounds" }
    fn name(&self) -> &'static str { "ExitSounds" }
    fn description(&self) -> &'static str { "Configures the soundboard server used for voice exit sounds." }
}

// 21. expressionCloner
pub struct ExpressionClonerPlugin;
impl ExpressionClonerPlugin {
    pub fn sanitize_name(raw: &str) -> String {
        let s: String = raw.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        if s.len() < 2 { "cloned_emoji".to_string() } else { s }
    }
}
impl DarkcordPlugin for ExpressionClonerPlugin {
    fn id(&self) -> &'static str { "expressionCloner" }
    fn name(&self) -> &'static str { "ExpressionCloner" }
    fn description(&self) -> &'static str { "Sanitizes emote and sticker names when cloning to another server." }
}

// 22. expressionManager
pub struct ExpressionManagerPlugin;
impl ExpressionManagerPlugin {
    pub fn is_valid_shortcode(name: &str) -> bool {
        (2..=32).contains(&name.len()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    }
}
impl DarkcordPlugin for ExpressionManagerPlugin {
    fn id(&self) -> &'static str { "expressionManager" }
    fn name(&self) -> &'static str { "ExpressionManager" }
    fn description(&self) -> &'static str { "Validates custom emoji and sticker shortcodes for management actions." }
}

// 23. f8break
pub struct F8BreakPlugin;
impl F8BreakPlugin {
    pub fn pause_enabled(cfg: &DarkcordConfig) -> bool { cfg.is_enabled("f8break") }
}
impl DarkcordPlugin for F8BreakPlugin {
    fn id(&self) -> &'static str { "f8break" }
    fn name(&self) -> &'static str { "F8Break" }
    fn description(&self) -> &'static str { "Configures debug pause shortcut state (web DevTools legacy hook)." }
}

// 24. favEmojiFirst
pub struct FavEmojiFirstPlugin;
impl FavEmojiFirstPlugin {
    pub fn sort_favorites_first(all: &[String], favs: &HashSet<String>) -> Vec<String> {
        let mut out: Vec<String> = all.iter().filter(|e| favs.contains(*e)).cloned().collect();
        out.extend(all.iter().filter(|e| !favs.contains(*e)).cloned());
        out
    }
}
impl DarkcordPlugin for FavEmojiFirstPlugin {
    fn id(&self) -> &'static str { "favEmojiFirst" }
    fn name(&self) -> &'static str { "FavEmojiFirst" }
    fn description(&self) -> &'static str { "Prioritizes favorited emojis ahead of regular autocomplete results." }
}

// 25. favouriteAnything
pub struct FavouriteAnythingPlugin;
static FAV_ITEMS: LazyLock<Mutex<Vec<String>>> = LazyLock::new(|| Mutex::new(Vec::new()));
impl FavouriteAnythingPlugin {
    pub fn add(url: impl Into<String>) {
        let u = url.into();
        let mut list = FAV_ITEMS.lock();
        if !list.contains(&u) { list.push(u); }
    }
    pub fn list() -> Vec<String> { FAV_ITEMS.lock().clone() }
}
impl DarkcordPlugin for FavouriteAnythingPlugin {
    fn id(&self) -> &'static str { "favouriteAnything" }
    fn name(&self) -> &'static str { "FavouriteAnything" }
    fn description(&self) -> &'static str { "Bookmarks image, video, and file attachment URLs locally." }
}

// 26. fixImagesQuality
pub struct FixImagesQualityPlugin;
impl FixImagesQualityPlugin {
    pub fn strip_proxy_resize(url: &str) -> String {
        if let Some(base) = url.split('?').next() {
            return base.replace("media.discordapp.net", "cdn.discordapp.com");
        }
        url.to_string()
    }
}
impl DarkcordPlugin for FixImagesQualityPlugin {
    fn id(&self) -> &'static str { "fixImagesQuality" }
    fn name(&self) -> &'static str { "FixImagesQuality" }
    fn description(&self) -> &'static str { "Rewrites resized media.discordapp.net URLs to original CDN assets." }
}

// 27. flattenCopyServerInfo
pub struct FlattenCopyServerInfoPlugin;
impl FlattenCopyServerInfoPlugin {
    pub fn flatten_enabled(cfg: &DarkcordConfig) -> bool { cfg.is_enabled("flattenCopyServerInfo") }
}
impl DarkcordPlugin for FlattenCopyServerInfoPlugin {
    fn id(&self) -> &'static str { "flattenCopyServerInfo" }
    fn name(&self) -> &'static str { "FlattenCopyServerInfo" }
    fn description(&self) -> &'static str { "Places Copy Server Info items directly in the server context menu." }
}

// 28. folderNotificationSettings
pub struct FolderNotificationSettingsPlugin;
impl FolderNotificationSettingsPlugin {
    pub fn bulk_target_guilds(guilds_in_folder: &[u64]) -> Vec<u64> { guilds_in_folder.to_vec() }
}
impl DarkcordPlugin for FolderNotificationSettingsPlugin {
    fn id(&self) -> &'static str { "folderNotificationSettings" }
    fn name(&self) -> &'static str { "FolderNotificationSettings" }
    fn description(&self) -> &'static str { "Applies notification setting changes across all guilds in a folder." }
}

// 29. forceOwnerCrown
pub struct ForceOwnerCrownPlugin;
impl ForceOwnerCrownPlugin {
    pub fn show_crown(user_id: u64, owner_id: u64) -> bool { user_id == owner_id }
}
impl DarkcordPlugin for ForceOwnerCrownPlugin {
    fn id(&self) -> &'static str { "forceOwnerCrown" }
    fn name(&self) -> &'static str { "ForceOwnerCrown" }
    fn description(&self) -> &'static str { "Always displays the server owner crown regardless of member count." }
}

// 30. frequentQuickSwitcher
pub struct FrequentQuickSwitcherPlugin;
static CHANNEL_HITS: LazyLock<Mutex<HashMap<u64, u32>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
impl FrequentQuickSwitcherPlugin {
    pub fn record_visit(channel_id: u64) {
        *CHANNEL_HITS.lock().entry(channel_id).or_insert(0) += 1;
    }
    pub fn rank_channels(channels: &mut [u64]) {
        let hits = CHANNEL_HITS.lock();
        channels.sort_by_key(|c| std::cmp::Reverse(hits.get(c).copied().unwrap_or(0)));
    }
}
impl DarkcordPlugin for FrequentQuickSwitcherPlugin {
    fn id(&self) -> &'static str { "frequentQuickSwitcher" }
    fn name(&self) -> &'static str { "FrequentQuickSwitcher" }
    fn description(&self) -> &'static str { "Ranks quick switcher results by your most frequently visited channels." }
}

// 31. fullSearchContext
pub struct FullSearchContextPlugin;
impl FullSearchContextPlugin {
    pub fn enabled(cfg: &DarkcordConfig) -> bool { cfg.is_enabled("fullSearchContext") }
}
impl DarkcordPlugin for FullSearchContextPlugin {
    fn id(&self) -> &'static str { "fullSearchContext" }
    fn name(&self) -> &'static str { "FullSearchContext" }
    fn description(&self) -> &'static str { "Restores full message context menu options inside search results." }
}

// 32. fullUserInChatbox
pub struct FullUserInChatboxPlugin;
impl FullUserInChatboxPlugin {
    pub fn enabled(cfg: &DarkcordConfig) -> bool { cfg.is_enabled("fullUserInChatbox") }
}
impl DarkcordPlugin for FullUserInChatboxPlugin {
    fn id(&self) -> &'static str { "fullUserInChatbox" }
    fn name(&self) -> &'static str { "FullUserInChatbox" }
    fn description(&self) -> &'static str { "Enables rich interaction on user mentions inside the composer." }
}

// 33. gameActivityToggle
pub struct GameActivityTogglePlugin;
impl GameActivityTogglePlugin {
    pub fn should_share_game_activity(cfg: &DarkcordConfig) -> bool {
        cfg.get_bool("gameActivityToggle", "showCurrentGame", true)
    }
}
impl DarkcordPlugin for GameActivityTogglePlugin {
    fn id(&self) -> &'static str { "gameActivityToggle" }
    fn name(&self) -> &'static str { "GameActivityToggle" }
    fn description(&self) -> &'static str { "Provides a quick toggle for broadcasting current game activity." }
}

// 34. gifCollections
pub struct GifCollectionsPlugin;
static GIF_COLS: LazyLock<Mutex<HashMap<String, Vec<String>>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
impl GifCollectionsPlugin {
    pub fn add_to_collection(col: impl Into<String>, url: impl Into<String>) {
        GIF_COLS.lock().entry(col.into()).or_default().push(url.into());
    }
    pub fn get_collection(col: &str) -> Vec<String> {
        GIF_COLS.lock().get(col).cloned().unwrap_or_default()
    }
}
impl DarkcordPlugin for GifCollectionsPlugin {
    fn id(&self) -> &'static str { "gifCollections" }
    fn name(&self) -> &'static str { "GifCollections" }
    fn description(&self) -> &'static str { "Organizes favorite GIF URLs into named collections." }
}

// 35. gifPaste
pub struct GifPastePlugin;
impl GifPastePlugin {
    pub fn insert_instead_of_send(cfg: &DarkcordConfig) -> bool { cfg.is_enabled("gifPaste") }
}
impl DarkcordPlugin for GifPastePlugin {
    fn id(&self) -> &'static str { "gifPaste" }
    fn name(&self) -> &'static str { "GifPaste" }
    fn description(&self) -> &'static str { "Inserts picked GIF links into the composer instead of sending immediately." }
}

pub fn wave2_batch4_plugins() -> Vec<Box<dyn DarkcordPlugin>> {
    vec![
        Box::new(BlockKrispPlugin),
        Box::new(BypassPinPromptPlugin),
        Box::new(ChannelTabsPlugin),
        Box::new(CleanerChannelGroupsPlugin),
        Box::new(ClickableRolesPlugin),
        Box::new(ClientSideBlockPlugin),
        Box::new(ClipsEnhancementsPlugin),
        Box::new(ColorSightedPlugin),
        Box::new(CommandPalettePlugin),
        Box::new(ConsoleJanitorPlugin),
        Box::new(CustomCommandsPlugin),
        Box::new(CustomFolderIconsPlugin),
        Box::new(CustomStatusTimeoutsPlugin),
        Box::new(DecorPlugin),
        Box::new(DirectFileDownloadPlugin),
        Box::new(DisableCamerasPlugin),
        Box::new(DownloadAllAttachmentsPlugin),
        Box::new(DragifyPlugin),
        Box::new(DuplicateCategoryPlugin),
        Box::new(ExitSoundsPlugin),
        Box::new(ExpressionClonerPlugin),
        Box::new(ExpressionManagerPlugin),
        Box::new(F8BreakPlugin),
        Box::new(FavEmojiFirstPlugin),
        Box::new(FavouriteAnythingPlugin),
        Box::new(FixImagesQualityPlugin),
        Box::new(FlattenCopyServerInfoPlugin),
        Box::new(FolderNotificationSettingsPlugin),
        Box::new(ForceOwnerCrownPlugin),
        Box::new(FrequentQuickSwitcherPlugin),
        Box::new(FullSearchContextPlugin),
        Box::new(FullUserInChatboxPlugin),
        Box::new(GameActivityTogglePlugin),
        Box::new(GifCollectionsPlugin),
        Box::new(GifPastePlugin),
    ]
}
