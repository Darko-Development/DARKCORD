use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

#[derive(Debug, Clone, Default)]
pub struct DarkcordConfig {
    pub enabled: BTreeMap<String, bool>,
    pub settings: BTreeMap<String, Map<String, Value>>,
}

impl DarkcordConfig {
    pub fn default_path() -> PathBuf {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME")
            && !xdg.is_empty()
        {
            return PathBuf::from(xdg).join("discord-phoenix").join("darkcord-plugins.json");
        }
        if let Ok(appdata) = std::env::var("APPDATA")
            && !appdata.is_empty()
        {
            return PathBuf::from(appdata).join("discord-phoenix").join("darkcord-plugins.json");
        }
        if let Ok(home) = std::env::var("HOME")
            && !home.is_empty()
        {
            return PathBuf::from(home).join(".config").join("discord-phoenix").join("darkcord-plugins.json");
        }
        PathBuf::from("darkcord-plugins.json")
    }

    pub fn load(path: &Path) -> Self {
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::with_safe_defaults();
        };
        let Ok(Value::Object(root)) = serde_json::from_str(&raw) else {
            return Self::with_safe_defaults();
        };
        let mut cfg = Self::with_safe_defaults();
        if let Some(Value::Object(enabled)) = root.get("enabled") {
            for (k, v) in enabled {
                if let Some(b) = v.as_bool() {
                    cfg.enabled.insert(k.clone(), b);
                }
            }
        }
        if let Some(Value::Object(settings)) = root.get("settings") {
            for (k, v) in settings {
                if let Value::Object(map) = v {
                    cfg.settings.insert(k.clone(), map.clone());
                }
            }
        }
        cfg
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut enabled_obj = Map::new();
        for (k, v) in &self.enabled {
            enabled_obj.insert(k.clone(), Value::Bool(*v));
        }
        let mut settings_obj = Map::new();
        for (k, v) in &self.settings {
            settings_obj.insert(k.clone(), Value::Object(v.clone()));
        }
        let mut root = Map::new();
        root.insert("enabled".to_string(), Value::Object(enabled_obj));
        root.insert("settings".to_string(), Value::Object(settings_obj));
        let json = serde_json::to_string_pretty(&Value::Object(root))
            .map_err(std::io::Error::other)?;
        fs::write(path, json)
    }

    pub fn with_safe_defaults() -> Self {
        let mut enabled = BTreeMap::new();
        // Synced with normal non-Phoenix Darkcord enabledByDefault: true plugins
        // (51 matching IDs across src/darkcordplugins/ and src/plugins/; all other plugins default off).
        for id in [
            "abreviation",
            "antiMoveDeco",
            "autoCorrect",
            "autoReply",
            "autoResponder",
            "autoStealAvatar",
            "autoTranslateDarkcord",
            "autoUnmute",
            "bigFileUpload",
            "callTimer",
            "cancelFriendRequest",
            "channelWallpaper",
            "ClientDiagnostics",
            "crashHandler",
            "darkosLinkChecker",
            "disableCallIdle",
            "DynamicIslande",
            "fakeAccount",
            "FakeDeafenMute",
            "fakeFriends",
            "fastDiscord",
            "fastPFP",
            "gifConvertor",
            "hideAttachments",
            "inRole",
            "lastSeen",
            "lockGroup",
            "messageCleaner",
            "messageLoggerEnhanced",
            "muteAllServers",
            "mutualScanner",
            "noNitroUpsell",
            "noUnblockToJump",
            "optimisations",
            "pinDms",
            "previewMessage",
            "realtimeTimestamps",
            "resetTheServer",
            "reverseImageSearch",
            "SaveThem",
            "SaveVideos",
            "SecureBookmarks",
            "selfDestruct",
            "showHiddenThings",
            "showID",
            "silentDelete",
            "silentEdit",
            "spotifyCrack",
            "staffDetector",
            "streamProof",
            "Surveillance",
            "translate",
            "unlimitedAccounts",
            "validUser",
            "viewIcons",
            "voiceChannelSearch",
            "voiceDictation",
            "voiceHighQuality",
            "voiceMessages",
            "voiceSessions",
            "VolumeBooster",
            "webCordHardened",
        ] {
            enabled.insert(id.to_string(), true);
        }
        Self {
            enabled,
            settings: BTreeMap::new(),
        }
    }

    pub fn is_enabled(&self, id: &str) -> bool {
        self.enabled.get(id).copied().unwrap_or(false)
    }

    pub fn set_enabled(&mut self, id: &str, value: bool) {
        self.enabled.insert(id.to_string(), value);
    }

    pub fn get_str(&self, plugin: &str, key: &str, default: &str) -> String {
        self.settings
            .get(plugin)
            .and_then(|m| m.get(key))
            .and_then(Value::as_str)
            .unwrap_or(default)
            .to_string()
    }

    pub fn get_bool(&self, plugin: &str, key: &str, default: bool) -> bool {
        self.settings
            .get(plugin)
            .and_then(|m| m.get(key))
            .and_then(Value::as_bool)
            .unwrap_or(default)
    }

    pub fn get_usize(&self, plugin: &str, key: &str, default: usize) -> usize {
        self.settings
            .get(plugin)
            .and_then(|m| m.get(key))
            .and_then(Value::as_u64)
            .map(|n| n as usize)
            .unwrap_or(default)
    }

    pub fn get_string_list(&self, plugin: &str, key: &str) -> Vec<String> {
        self.settings
            .get(plugin)
            .and_then(|m| m.get(key))
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn get_value(&self, plugin: &str, key: &str) -> Option<&Value> {
        self.settings.get(plugin).and_then(|m| m.get(key))
    }

    pub fn set_value(&mut self, plugin: &str, key: &str, value: Value) {
        self.settings
            .entry(plugin.to_string())
            .or_default()
            .insert(key.to_string(), value);
    }
}
